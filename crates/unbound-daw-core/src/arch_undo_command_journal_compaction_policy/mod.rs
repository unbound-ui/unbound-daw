use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const ROOT_NODE_ID: u64 = 0;
const MAIN_BRANCH_ID: u64 = 1;

fn add_u64(dst: &mut u64, v: u64) {
    *dst = dst.saturating_add(v);
}

fn sub_u64(dst: &mut u64, v: u64) {
    *dst = dst.saturating_sub(v);
}

fn alloc_id(slot: &mut u64) -> u64 {
    let id = *slot;
    *slot = id.saturating_add(1);
    id
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JournalPolicyError {
    InvalidConfig(&'static str, &'static str),
    NodeNotFound(u64),
    EmptyCommandLabel,
    InvalidPayloadSize(u64),
    InvalidParameterDelta,
    TransactionDepthExceeded(usize),
    NoActiveTransaction,
    TransactionStillOpen { active_depth: usize },
    CannotUndoAtRoot,
    CheckpointAnchorInvalid(u64),
    WalChecksumMismatch { lsn: u64, want: u64, actual: u64 },
    WalLsnOutOfOrder(u64, u64),
    WalStrictRecoveryFailed { lsn: u64, reason: String },
    TimestampRegression(u64, u64),
}

impl fmt::Display for JournalPolicyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(k, d) => write!(f, "策略配置无效（{}）：{}", k, d),
            Self::NodeNotFound(id) => write!(f, "未找到历史节点：{}", id),
            Self::EmptyCommandLabel => write!(f, "命令日志条目名称不能为空白"),
            Self::InvalidPayloadSize(b) => write!(f, "命令载荷字节数非法：{}", b),
            Self::InvalidParameterDelta => write!(f, "参数微调命令必须携带参数增量与合并键"),
            Self::TransactionDepthExceeded(m) => write!(f, "事务嵌套深度超过上限：{}", m),
            Self::NoActiveTransaction => write!(f, "当前不存在活动命令事务"),
            Self::TransactionStillOpen { active_depth } => {
                write!(f, "存在 {} 层未提交事务", active_depth)
            }
            Self::CannotUndoAtRoot => write!(f, "当前已位于根节点，无法撤销"),
            Self::CheckpointAnchorInvalid(id) => write!(f, "检查点锚定节点 {} 无效或已折叠", id),
            Self::WalChecksumMismatch { lsn, want, actual } => {
                write!(f, "日志 {} 校验和不匹配：{:#x}!={:#x}", lsn, want, actual)
            }
            Self::WalLsnOutOfOrder(w, a) => write!(f, "日志序号乱序：{}!={}", w, a),
            Self::WalStrictRecoveryFailed { lsn, reason } => {
                write!(f, "严格模式日志 {} 失败：{}", lsn, reason)
            }
            Self::TimestampRegression(p, c) => write!(f, "时间戳回退：{}->{}", p, c),
        }
    }
}

impl std::error::Error for JournalPolicyError {}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CommandKind {
    ParameterAdjust = 1,
    ClipMove = 2,
    ClipSplit = 3,
    AutomationEdit = 4,
    PluginStateMutation = 5,
    TrackRoutingChange = 6,
    TempoMapEdit = 7,
    BulkStructuralRefactor = 8,
}

impl CommandKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ParameterAdjust => "参数微调",
            Self::ClipMove => "片段移动",
            Self::ClipSplit => "片段切分",
            Self::AutomationEdit => "自动化包络编辑",
            Self::PluginStateMutation => "插件状态变更",
            Self::TrackRoutingChange => "轨道路由重构",
            Self::TempoMapEdit => "速度映射修改",
            Self::BulkStructuralRefactor => "批量工程结构重构",
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StorageTier {
    HotMemory = 1,
    ColdDisk = 2,
    FoldedSummary = 3,
}

impl StorageTier {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::HotMemory => "热内存层",
            Self::ColdDisk => "冷磁盘层",
            Self::FoldedSummary => "已折叠摘要层",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum WatermarkLevel {
    #[default]
    Normal,
    MemorySoft,
    MemoryHard,
    DiskSoft,
    DiskHard,
    DualHardEmergency,
}

impl WatermarkLevel {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Normal => "正常水位",
            Self::MemorySoft => "内存软水位预警",
            Self::MemoryHard => "内存硬水位告警",
            Self::DiskSoft => "磁盘软水位预警",
            Self::DiskHard => "磁盘硬水位告警",
            Self::DualHardEmergency => "内存磁盘双硬水位紧急",
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompactionPhase {
    #[default]
    Idle,
    SpillingColdDeltas,
    PruningInactiveBranches,
    FoldingPreCheckpointChain,
    ReclaimingOrphanCheckpoints,
    Cooldown,
    BlockedAllProtected,
}

impl CompactionPhase {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲待命",
            Self::SpillingColdDeltas => "冷增量落盘换出",
            Self::PruningInactiveBranches => "非活动分支预算剪枝",
            Self::FoldingPreCheckpointChain => "检查点前链增量折叠",
            Self::ReclaimingOrphanCheckpoints => "孤立快照检查点回收",
            Self::Cooldown => "压缩冷却期",
            Self::BlockedAllProtected => "全量受保护无法回收",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CoalesceRejectionReason {
    Disabled,
    BarrierCommandKind,
    KeyMismatch,
    SourceMismatch,
    WindowExpired,
    MaxMergedStepsReached,
    MaxCumulativeDeltaReached,
    CrossTransactionForbidden,
    CursorNotAtBranchTip,
    SavePointBoundary,
    CheckpointBoundary,
    NoPreviousCommand,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoalesceDecision {
    Merged {
        target_node_id: u64,
        merged_steps: u32,
        bytes_saved: u64,
    },
    CancelledNoOp {
        removed_node_id: u64,
        bytes_reclaimed: u64,
    },
    OpenedNewEntry {
        new_node_id: u64,
        reason: CoalesceRejectionReason,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckpointTriggerReason {
    CommandIntervalReached,
    ByteIntervalReached,
    TimeIntervalReached,
    StructuralBarrier,
    ExplicitSavePoint,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckpointDecision {
    Required {
        reason: CheckpointTriggerReason,
    },
    Deferred {
        commands_since_last: u64,
        bytes_since_last: u64,
        elapsed_ms: u64,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RecoveryMode {
    StopAtFirstCorruption,
    TruncateTailCorruption,
    StrictRejectAnyError,
}

impl RecoveryMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::StopAtFirstCorruption => "遇首处损坏停止并保留已验证前缀",
            Self::TruncateTailCorruption => "自动截断尾部撕裂帧并回滚未提交事务",
            Self::StrictRejectAnyError => "严格拒绝任意校验和或序号异常",
        }
    }
}

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WalRecordKind {
    CommandAppend = 1,
    CommandCoalescePatch = 2,
    TransactionCommit = 3,
    TransactionAbort = 4,
    CheckpointSeal = 5,
    CompactionMarker = 6,
    BranchPruneMarker = 7,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoalescePolicy {
    pub enabled: bool,
    pub window_ms: u64,
    pub max_merged_steps: u32,
    pub max_cumulative_delta_q16: u64,
    pub allow_cross_transaction_merge: bool,
    pub same_source_only: bool,
    pub cancel_noop_within_deadband_q16: u64,
    pub barrier_kinds: BTreeSet<CommandKind>,
}

impl Default for CoalescePolicy {
    fn default() -> Self {
        use CommandKind as K;
        Self {
            enabled: true,
            window_ms: 450,
            max_merged_steps: 64,
            max_cumulative_delta_q16: 65536 * 24,
            allow_cross_transaction_merge: false,
            same_source_only: true,
            cancel_noop_within_deadband_q16: 4,
            barrier_kinds: BTreeSet::from([
                K::TrackRoutingChange,
                K::TempoMapEdit,
                K::BulkStructuralRefactor,
            ]),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchPrunePolicy {
    pub max_branches: usize,
    pub max_inactive_branch_nodes: usize,
    pub inactive_branch_ttl_ms: u64,
    pub protected_recent_branches: usize,
    pub preserve_pinned_branches: bool,
    pub preserve_save_points: bool,
}

impl Default for BranchPrunePolicy {
    fn default() -> Self {
        Self {
            max_branches: 16,
            max_inactive_branch_nodes: 256,
            inactive_branch_ttl_ms: 3_600_000,
            protected_recent_branches: 2,
            preserve_pinned_branches: true,
            preserve_save_points: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointPolicy {
    pub interval_commands: u64,
    pub interval_bytes: u64,
    pub interval_ms: u64,
    pub max_retained_checkpoints: usize,
    pub always_on_structural_barrier: bool,
    pub compression_ratio_permille: u32,
}

impl Default for CheckpointPolicy {
    fn default() -> Self {
        Self {
            interval_commands: 32,
            interval_bytes: 512 * 1024,
            interval_ms: 120_000,
            max_retained_checkpoints: 12,
            always_on_structural_barrier: true,
            compression_ratio_permille: 450,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DualWatermarkConfig {
    pub memory_soft_bytes: u64,
    pub memory_hard_bytes: u64,
    pub disk_soft_bytes: u64,
    pub disk_hard_bytes: u64,
    pub compaction_batch_limit: usize,
    pub min_active_tail_nodes: usize,
    pub cold_spill_age_ms: u64,
    pub cooldown_ms: u64,
}

impl Default for DualWatermarkConfig {
    fn default() -> Self {
        Self {
            memory_soft_bytes: 16 * 1024 * 1024,
            memory_hard_bytes: 32 * 1024 * 1024,
            disk_soft_bytes: 128 * 1024 * 1024,
            disk_hard_bytes: 256 * 1024 * 1024,
            compaction_batch_limit: 64,
            min_active_tail_nodes: 8,
            cold_spill_age_ms: 30_000,
            cooldown_ms: 5_000,
        }
    }
}

impl DualWatermarkConfig {
    pub fn evaluate_level(&self, mem: u64, disk: u64) -> WatermarkLevel {
        use WatermarkLevel as W;
        match (mem >= self.memory_hard_bytes, disk >= self.disk_hard_bytes) {
            (true, true) => W::DualHardEmergency,
            (true, false) => W::MemoryHard,
            (false, true) => W::DiskHard,
            _ if mem >= self.memory_soft_bytes => W::MemorySoft,
            _ if disk >= self.disk_soft_bytes => W::DiskSoft,
            _ => W::Normal,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalPolicyConfig {
    pub coalesce: CoalescePolicy,
    pub branch_prune: BranchPrunePolicy,
    pub checkpoint: CheckpointPolicy,
    pub watermark: DualWatermarkConfig,
    pub max_transaction_depth: usize,
}

impl Default for JournalPolicyConfig {
    fn default() -> Self {
        Self {
            coalesce: CoalescePolicy::default(),
            branch_prune: BranchPrunePolicy::default(),
            checkpoint: CheckpointPolicy::default(),
            watermark: DualWatermarkConfig::default(),
            max_transaction_depth: 8,
        }
    }
}

impl JournalPolicyConfig {
    pub fn validate(&self) -> Result<(), JournalPolicyError> {
        let (c, b, k, w) = (
            &self.coalesce,
            &self.branch_prune,
            &self.checkpoint,
            &self.watermark,
        );
        let err = |k, m| Err(JournalPolicyError::InvalidConfig(k, m));
        if c.enabled
            && (c.window_ms == 0 || c.max_merged_steps == 0 || c.max_cumulative_delta_q16 == 0)
        {
            return err("coalesce", "合并窗口、步数与偏移上限须大于 0");
        }
        if b.max_branches == 0
            || b.max_inactive_branch_nodes == 0
            || b.protected_recent_branches > b.max_branches
        {
            return err("branch_prune", "分支剪枝预算参数越界");
        }
        if k.interval_commands == 0
            || k.interval_bytes == 0
            || k.interval_ms == 0
            || k.max_retained_checkpoints < 2
            || k.compression_ratio_permille == 0
            || k.compression_ratio_permille > 1000
        {
            return err("checkpoint", "检查点间隔或压缩比非法");
        }
        if w.memory_soft_bytes < 4096 || w.memory_hard_bytes <= w.memory_soft_bytes {
            return err("watermark.memory_hard_bytes", "内存硬水位必须大于软水位");
        }
        if w.disk_soft_bytes < 16384 || w.disk_hard_bytes <= w.disk_soft_bytes {
            return err("watermark.disk_hard_bytes", "磁盘硬水位必须大于软水位");
        }
        if w.compaction_batch_limit == 0
            || w.compaction_batch_limit > 4096
            || w.min_active_tail_nodes == 0
        {
            return err("watermark.compaction", "压缩批大小或尾保护数非法");
        }
        if self.max_transaction_depth == 0 || self.max_transaction_depth > 64 {
            return err("journal", "事务最大嵌套深度非法");
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct CoalesceKey {
    pub target_id: u64,
    pub param_index: u32,
    pub source_tag: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParameterDelta {
    pub before_q16: i64,
    pub after_q16: i64,
    pub cumulative_abs_delta_q16: u64,
}

impl ParameterDelta {
    pub fn new(before_q16: i64, after_q16: i64) -> Self {
        Self {
            before_q16,
            after_q16,
            cumulative_abs_delta_q16: before_q16.abs_diff(after_q16),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSubmission {
    pub kind: CommandKind,
    pub label: String,
    pub timestamp_ms: u64,
    pub payload_bytes: u64,
    pub payload_hash: u64,
    pub coalesce_key: Option<CoalesceKey>,
    pub param_delta: Option<ParameterDelta>,
    pub force_no_coalesce: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandRecord {
    pub kind: CommandKind,
    pub last_updated_ms: u64,
    pub memory_bytes: u64,
    pub disk_bytes: u64,
    pub original_payload_bytes: u64,
    pub payload_hash: u64,
    pub coalesce_key: Option<CoalesceKey>,
    pub param_delta: Option<ParameterDelta>,
    pub transaction_id: Option<u64>,
    pub merged_steps: u32,
    pub storage_tier: StorageTier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct TxFrame(u64, u64, u64, Vec<u64>, u64);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitTransactionSummary {
    pub transaction_id: u64,
    pub committed_nodes: usize,
    pub total_bytes: u64,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HistoryNode {
    pub node_id: u64,
    pub parent_id: Option<u64>,
    pub children: Vec<u64>,
    pub branch_id: u64,
    pub depth: u64,
    pub pinned: bool,
    pub save_point_id: Option<u64>,
    pub checkpoint_id: Option<u64>,
    pub command: Option<CommandRecord>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchSummary(pub u64, pub usize, pub u64, pub bool, pub bool, pub u64);

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BranchPruneReport {
    pub pruned_branch_ids: Vec<u64>,
    pub pruned_node_count: usize,
    pub reclaimed_memory_bytes: u64,
    pub reclaimed_disk_bytes: u64,
    pub skipped_protected_branches: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRecord {
    pub checkpoint_id: u64,
    pub anchor_node_id: u64,
    pub compressed_bytes: u64,
    pub state_hash_fnv64: u64,
    pub pinned: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReconstructionPlan {
    pub base_checkpoint_id: Option<u64>,
    pub replay_node_ids: Vec<u64>,
    pub total_replay_bytes: u64,
    pub uses_checkpoint: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResourceUsageSnapshot {
    pub memory_bytes: u64,
    pub disk_bytes: u64,
    pub folded_node_count: usize,
    pub watermark_level: WatermarkLevel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompactionAction {
    SpillNodeToDisk(u64, u64),
    PruneBranch(u64, usize, u64, u64),
    FoldPreCheckpointNode(u64, u64, u64),
    ReclaimCheckpoint(u64, u64),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CompactionStepReport {
    pub phase_after: CompactionPhase,
    pub watermark_before: WatermarkLevel,
    pub watermark_after: WatermarkLevel,
    pub actions: Vec<CompactionAction>,
    pub reclaimed_memory_bytes: u64,
    pub reclaimed_disk_bytes: u64,
    pub spilled_to_disk_bytes: u64,
    pub folded_nodes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalFrame {
    pub lsn: u64,
    pub timestamp_ms: u64,
    pub kind: WalRecordKind,
    pub node_id: u64,
    pub transaction_id: u64,
    pub payload_hash: u64,
    pub prev_checksum: u64,
    pub frame_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalReplayAnomaly {
    pub lsn: u64,
    pub reason_zh: String,
    pub truncated: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalRecoveryReport {
    pub valid_frames_applied: usize,
    pub rolled_back_transactions: Vec<u64>,
    pub recovered_command_nodes: BTreeSet<u64>,
    pub recovered_checkpoints: BTreeSet<u64>,
    pub anomalies: Vec<WalReplayAnomaly>,
    pub final_lsn: u64,
    pub final_checksum: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditFinding(pub bool, pub Option<u64>, pub String);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JournalAuditReport {
    pub passed: bool,
    pub verified_memory_bytes: u64,
    pub verified_disk_bytes: u64,
    pub state_digest_fnv64: u64,
    pub findings: Vec<AuditFinding>,
}

pub fn compute_fnv1a_64(bytes: &[u8]) -> u64 {
    fnv1a_extend(FNV1A_OFFSET_BASIS, bytes)
}

pub fn fnv1a_extend(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash = (hash ^ u64::from(b)).wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_u64(hash: u64, v: u64) -> u64 {
    fnv1a_extend(hash, &v.to_le_bytes())
}

pub fn compute_wal_frame_checksum(f: &WalFrame) -> u64 {
    let h = fnv1a_extend(
        fnv1a_u64(fnv1a_u64(FNV1A_OFFSET_BASIS, f.lsn), f.timestamp_ms),
        &[f.kind as u8],
    );
    [f.node_id, f.transaction_id, f.payload_hash, f.prev_checksum]
        .into_iter()
        .fold(h, fnv1a_u64)
}

fn validate_wal_frame(f: &WalFrame, w_lsn: u64, w_prev: u64) -> Result<(), JournalPolicyError> {
    if f.lsn != w_lsn {
        return Err(JournalPolicyError::WalLsnOutOfOrder(w_lsn, f.lsn));
    }
    let calc = compute_wal_frame_checksum(f);
    let bad = if f.prev_checksum != w_prev {
        Some((w_prev, f.prev_checksum))
    } else if calc != f.frame_checksum {
        Some((calc, f.frame_checksum))
    } else {
        None
    };
    if let Some((want, actual)) = bad {
        return Err(JournalPolicyError::WalChecksumMismatch {
            lsn: f.lsn,
            want,
            actual,
        });
    }
    Ok(())
}

pub struct WalRecoveryEngine;

impl WalRecoveryEngine {
    pub fn replay_frames(
        frames: &[WalFrame],
        mode: RecoveryMode,
    ) -> Result<WalRecoveryReport, JournalPolicyError> {
        use WalRecordKind as K;
        let (mut prev, mut lsn, mut applied) = (FNV1A_OFFSET_BASIS, 0u64, 0usize);
        let (mut cmds, mut cps, mut anomalies) = (BTreeSet::new(), BTreeSet::new(), Vec::new());
        let mut open_tx: BTreeMap<u64, Vec<u64>> = BTreeMap::new();
        for (idx, f) in frames.iter().enumerate() {
            if let Err(err) = validate_wal_frame(f, lsn + 1, prev) {
                if mode == RecoveryMode::StrictRejectAnyError {
                    return Err(err);
                }
                let tr = mode == RecoveryMode::TruncateTailCorruption;
                let reason_zh = if tr {
                    format!("{}，第 {} 帧截断", err, idx + 1)
                } else {
                    err.to_string()
                };
                anomalies.push(WalReplayAnomaly {
                    lsn: f.lsn,
                    reason_zh,
                    truncated: tr,
                });
                break;
            }
            match f.kind {
                K::CommandAppend if f.transaction_id > 0 => {
                    open_tx.entry(f.transaction_id).or_default().push(f.node_id)
                }
                K::CommandAppend | K::CommandCoalescePatch if f.transaction_id == 0 => {
                    cmds.insert(f.node_id);
                }
                K::TransactionCommit => {
                    if let Some(ns) = open_tx.remove(&f.transaction_id) {
                        cmds.extend(ns);
                    }
                }
                K::TransactionAbort => {
                    open_tx.remove(&f.transaction_id);
                }
                K::CheckpointSeal => {
                    cps.insert(f.node_id);
                }
                _ => {}
            }
            (applied, lsn, prev) = (applied + 1, f.lsn, f.frame_checksum);
        }
        let rolled_back_transactions: Vec<u64> = open_tx.keys().copied().collect();
        if mode == RecoveryMode::StrictRejectAnyError && !rolled_back_transactions.is_empty() {
            let reason = format!("检测到 {} 个未提交事务", rolled_back_transactions.len());
            return Err(JournalPolicyError::WalStrictRecoveryFailed { lsn, reason });
        }
        Ok(WalRecoveryReport {
            valid_frames_applied: applied,
            rolled_back_transactions,
            recovered_command_nodes: cmds,
            recovered_checkpoints: cps,
            anomalies,
            final_lsn: lsn,
            final_checksum: prev,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct UndoCommandJournalEngine {
    config: JournalPolicyConfig,
    nodes: BTreeMap<u64, HistoryNode>,
    checkpoints: BTreeMap<u64, CheckpointRecord>,
    wal: Vec<WalFrame>,
    tx_stack: Vec<TxFrame>,
    cursor_node_id: u64,
    active_branch_id: u64,
    phase: CompactionPhase,
    branch_touched: BTreeMap<u64, u64>,
    ids: [u64; 6],
    last_wal_checksum: u64,
    last_ts: u64,
    last_cp_ts: u64,
    cmds_since_cp: u64,
    bytes_since_cp: u64,
    mem_bytes: u64,
    disk_bytes: u64,
    last_compact_ts: Option<u64>,
}

impl UndoCommandJournalEngine {
    pub fn new(config: JournalPolicyConfig) -> Result<Self, JournalPolicyError> {
        config.validate()?;
        let root = HistoryNode {
            branch_id: MAIN_BRANCH_ID,
            pinned: true,
            ..HistoryNode::default()
        };
        Ok(Self {
            config,
            nodes: BTreeMap::from([(ROOT_NODE_ID, root)]),
            active_branch_id: MAIN_BRANCH_ID,
            branch_touched: BTreeMap::from([(MAIN_BRANCH_ID, 0)]),
            ids: [1, MAIN_BRANCH_ID + 1, 1, 1, 1, 1],
            last_wal_checksum: FNV1A_OFFSET_BASIS,
            ..Self::default()
        })
    }

    pub fn cursor_node_id(&self) -> u64 {
        self.cursor_node_id
    }
    pub fn active_transaction_depth(&self) -> usize {
        self.tx_stack.len()
    }
    pub fn node(&self, id: u64) -> Option<&HistoryNode> {
        self.nodes.get(&id)
    }
    pub fn checkpoint(&self, id: u64) -> Option<&CheckpointRecord> {
        self.checkpoints.get(&id)
    }
    pub fn wal_frames(&self) -> &[WalFrame] {
        &self.wal
    }
    pub fn checkpoint_count(&self) -> usize {
        self.checkpoints.len()
    }

    fn watermark(&self) -> WatermarkLevel {
        self.config
            .watermark
            .evaluate_level(self.mem_bytes, self.disk_bytes)
    }

    fn ensure_no_open_tx(&self) -> Result<(), JournalPolicyError> {
        let active_depth = self.tx_stack.len();
        (active_depth == 0)
            .then_some(())
            .ok_or(JournalPolicyError::TransactionStillOpen { active_depth })
    }

    fn advance_ts(&mut self, ts: u64) -> Result<(), JournalPolicyError> {
        if ts < self.last_ts {
            return Err(JournalPolicyError::TimestampRegression(self.last_ts, ts));
        }
        self.last_ts = ts;
        Ok(())
    }

    fn push_wal(&mut self, kind: WalRecordKind, nid: u64, tx: u64, hash: u64) -> u64 {
        let lsn = alloc_id(&mut self.ids[5]);
        let mut f = WalFrame {
            lsn,
            timestamp_ms: self.last_ts,
            kind,
            node_id: nid,
            transaction_id: tx,
            payload_hash: hash,
            prev_checksum: self.last_wal_checksum,
            frame_checksum: 0,
        };
        f.frame_checksum = compute_wal_frame_checksum(&f);
        self.last_wal_checksum = f.frame_checksum;
        self.wal.push(f);
        lsn
    }

    pub fn begin_transaction(&mut self, label: String, ts: u64) -> Result<u64, JournalPolicyError> {
        if label.trim().is_empty() {
            return Err(JournalPolicyError::EmptyCommandLabel);
        }
        self.advance_ts(ts)?;
        let cap = self.config.max_transaction_depth;
        if self.tx_stack.len() >= cap {
            return Err(JournalPolicyError::TransactionDepthExceeded(cap));
        }
        let id = alloc_id(&mut self.ids[2]);
        let (c, b) = (self.cursor_node_id, self.active_branch_id);
        self.tx_stack.push(TxFrame(id, c, b, Vec::new(), 0));
        Ok(id)
    }

    pub fn commit_transaction(
        &mut self,
        ts: u64,
    ) -> Result<CommitTransactionSummary, JournalPolicyError> {
        self.advance_ts(ts)?;
        let f = self
            .tx_stack
            .pop()
            .ok_or(JournalPolicyError::NoActiveTransaction)?;
        let (committed_nodes, total_bytes) = (f.3.len(), f.4);
        if let Some(p) = self.tx_stack.last_mut() {
            p.3.extend(f.3);
            add_u64(&mut p.4, total_bytes);
        }
        let h = compute_fnv1a_64(&f.0.to_le_bytes());
        self.push_wal(
            WalRecordKind::TransactionCommit,
            self.cursor_node_id,
            f.0,
            h,
        );
        Ok(CommitTransactionSummary {
            transaction_id: f.0,
            committed_nodes,
            total_bytes,
        })
    }

    pub fn abort_transaction(&mut self, ts: u64) -> Result<usize, JournalPolicyError> {
        self.advance_ts(ts)?;
        let f = self
            .tx_stack
            .pop()
            .ok_or(JournalPolicyError::NoActiveTransaction)?;
        let removed =
            f.3.iter()
                .rev()
                .filter(|&&nid| self.remove_leaf_node(nid))
                .count();
        (self.cursor_node_id, self.active_branch_id) = (f.1, f.2);
        let h = compute_fnv1a_64(&f.0.to_le_bytes());
        self.push_wal(WalRecordKind::TransactionAbort, self.cursor_node_id, f.0, h);
        Ok(removed)
    }

    fn detach_cp(&mut self, cp_id: u64) -> u64 {
        let Some(cp) = self.checkpoints.remove(&cp_id) else {
            return 0;
        };
        sub_u64(&mut self.disk_bytes, cp.compressed_bytes);
        if let Some(n) = self.nodes.get_mut(&cp.anchor_node_id)
            && n.checkpoint_id == Some(cp_id)
        {
            n.checkpoint_id = None;
        }
        cp.compressed_bytes
    }

    fn evict_node(&mut self, nid: u64) -> Option<(u64, u64)> {
        let rem = self.nodes.remove(&nid)?;
        let (mut m, mut d) = (0u64, 0u64);
        if let Some(c) = rem.command {
            (m, d) = (c.memory_bytes, c.disk_bytes);
            sub_u64(&mut self.mem_bytes, m);
            sub_u64(&mut self.disk_bytes, d);
        }
        if let Some(cp) = rem.checkpoint_id {
            add_u64(&mut d, self.detach_cp(cp));
        }
        if let Some(p) = rem.parent_id.and_then(|id| self.nodes.get_mut(&id)) {
            p.children.retain(|&c| c != nid);
        }
        Some((m, d))
    }

    fn remove_leaf_node(&mut self, nid: u64) -> bool {
        nid != ROOT_NODE_ID
            && self.nodes.get(&nid).is_some_and(|n| n.children.is_empty())
            && self.evict_node(nid).is_some()
    }

    pub fn record_command(
        &mut self,
        sub: CommandSubmission,
    ) -> Result<CoalesceDecision, JournalPolicyError> {
        if sub.label.trim().is_empty() {
            return Err(JournalPolicyError::EmptyCommandLabel);
        }
        if sub.payload_bytes == 0 {
            return Err(JournalPolicyError::InvalidPayloadSize(0));
        }
        if sub.kind == CommandKind::ParameterAdjust
            && (sub.coalesce_key.is_none() || sub.param_delta.is_none())
        {
            return Err(JournalPolicyError::InvalidParameterDelta);
        }
        self.advance_ts(sub.timestamp_ms)?;
        let tx_opt = self.tx_stack.last().map(|t| t.0);
        let tx_raw = tx_opt.map_or(0, |id| id);
        let Some(reason) = self.eval_coalesce(&sub, tx_opt) else {
            return self.commit_coalesce(&sub, tx_raw);
        };
        let pid = self.cursor_node_id;
        let p = self
            .nodes
            .get(&pid)
            .ok_or(JournalPolicyError::NodeNotFound(pid))?;
        let (p_depth, p_branch, forked) = (p.depth, p.branch_id, !p.children.is_empty());
        let bid = if forked {
            alloc_id(&mut self.ids[1])
        } else {
            p_branch
        };
        let nid = alloc_id(&mut self.ids[0]);
        if let Some(p) = self.nodes.get_mut(&pid) {
            p.children.push(nid);
        }
        let rec = CommandRecord {
            kind: sub.kind,
            last_updated_ms: sub.timestamp_ms,
            memory_bytes: sub.payload_bytes,
            disk_bytes: 0,
            original_payload_bytes: sub.payload_bytes,
            payload_hash: sub.payload_hash,
            coalesce_key: sub.coalesce_key,
            param_delta: sub.param_delta,
            transaction_id: tx_opt,
            merged_steps: 1,
            storage_tier: StorageTier::HotMemory,
        };
        self.nodes.insert(
            nid,
            HistoryNode {
                node_id: nid,
                parent_id: Some(pid),
                branch_id: bid,
                depth: p_depth + 1,
                command: Some(rec),
                ..HistoryNode::default()
            },
        );
        (self.cursor_node_id, self.active_branch_id) = (nid, bid);
        self.branch_touched.insert(bid, sub.timestamp_ms);
        add_u64(&mut self.mem_bytes, sub.payload_bytes);
        add_u64(&mut self.cmds_since_cp, 1);
        add_u64(&mut self.bytes_since_cp, sub.payload_bytes);
        if let Some(tx) = self.tx_stack.last_mut() {
            tx.3.push(nid);
            add_u64(&mut tx.4, sub.payload_bytes);
        }
        self.push_wal(WalRecordKind::CommandAppend, nid, tx_raw, sub.payload_hash);
        Ok(CoalesceDecision::OpenedNewEntry {
            new_node_id: nid,
            reason,
        })
    }

    fn commit_coalesce(
        &mut self,
        sub: &CommandSubmission,
        tx_raw: u64,
    ) -> Result<CoalesceDecision, JournalPolicyError> {
        let tid = self.cursor_node_id;
        let db = self.config.coalesce.cancel_noop_within_deadband_q16;
        let node = self
            .nodes
            .get_mut(&tid)
            .ok_or(JournalPolicyError::NodeNotFound(tid))?;
        let (pinned, pid) = (node.pinned, node.parent_id);
        let cmd = node
            .command
            .as_mut()
            .ok_or(JournalPolicyError::NodeNotFound(tid))?;
        cmd.last_updated_ms = sub.timestamp_ms;
        cmd.merged_steps = cmd.merged_steps.saturating_add(1);
        cmd.payload_hash = fnv1a_u64(cmd.payload_hash, sub.payload_hash);
        let mut noop = false;
        if let (Some(pd), Some(nd)) = (cmd.param_delta.as_mut(), sub.param_delta) {
            add_u64(
                &mut pd.cumulative_abs_delta_q16,
                pd.after_q16.abs_diff(nd.after_q16),
            );
            pd.after_q16 = nd.after_q16;
            noop = pd.before_q16.abs_diff(pd.after_q16) <= db && !pinned;
        }
        let (steps, hash, rec) = (
            cmd.merged_steps,
            cmd.payload_hash,
            cmd.memory_bytes.saturating_add(cmd.disk_bytes),
        );
        self.push_wal(WalRecordKind::CommandCoalescePatch, tid, tx_raw, hash);
        if noop {
            self.cursor_node_id = pid.ok_or(JournalPolicyError::NodeNotFound(tid))?;
            self.remove_leaf_node(tid);
            if let Some(tx) = self.tx_stack.last_mut() {
                tx.3.retain(|&id| id != tid);
            }
            return Ok(CoalesceDecision::CancelledNoOp {
                removed_node_id: tid,
                bytes_reclaimed: rec,
            });
        }
        self.branch_touched
            .insert(self.active_branch_id, sub.timestamp_ms);
        Ok(CoalesceDecision::Merged {
            target_node_id: tid,
            merged_steps: steps,
            bytes_saved: sub.payload_bytes,
        })
    }

    fn eval_coalesce(
        &self,
        sub: &CommandSubmission,
        tx: Option<u64>,
    ) -> Option<CoalesceRejectionReason> {
        use CoalesceRejectionReason as R;
        let p = &self.config.coalesce;
        let cur = self.nodes.get(&self.cursor_node_id)?;
        let prev = match cur.command.as_ref() {
            _ if !p.enabled || sub.force_no_coalesce => return Some(R::Disabled),
            _ if p.barrier_kinds.contains(&sub.kind)
                || !matches!(
                    sub.kind,
                    CommandKind::ParameterAdjust | CommandKind::AutomationEdit
                ) =>
            {
                return Some(R::BarrierCommandKind);
            }
            Some(c) => c,
            None => return Some(R::NoPreviousCommand),
        };
        let (Some(pk), Some(nk)) = (prev.coalesce_key, sub.coalesce_key) else {
            return Some(R::KeyMismatch);
        };
        let same_k = prev.kind == sub.kind
            && pk.target_id == nk.target_id
            && pk.param_index == nk.param_index;
        let over_d = prev.param_delta.zip(sub.param_delta).is_some_and(|(a, b)| {
            a.cumulative_abs_delta_q16
                .saturating_add(a.after_q16.abs_diff(b.after_q16))
                > p.max_cumulative_delta_q16
        });
        if !cur.children.is_empty() {
            Some(R::CursorNotAtBranchTip)
        } else if cur.save_point_id.is_some() {
            Some(R::SavePointBoundary)
        } else if cur.checkpoint_id.is_some() || prev.storage_tier != StorageTier::HotMemory {
            Some(R::CheckpointBoundary)
        } else if !same_k {
            Some(R::KeyMismatch)
        } else if p.same_source_only && pk.source_tag != nk.source_tag {
            Some(R::SourceMismatch)
        } else if !p.allow_cross_transaction_merge && prev.transaction_id != tx {
            Some(R::CrossTransactionForbidden)
        } else if sub.timestamp_ms.saturating_sub(prev.last_updated_ms) > p.window_ms {
            Some(R::WindowExpired)
        } else if prev.merged_steps >= p.max_merged_steps {
            Some(R::MaxMergedStepsReached)
        } else if over_d {
            Some(R::MaxCumulativeDeltaReached)
        } else {
            None
        }
    }

    pub fn undo(&mut self) -> Result<u64, JournalPolicyError> {
        self.ensure_no_open_tx()?;
        let pid = self
            .nodes
            .get(&self.cursor_node_id)
            .and_then(|n| n.parent_id)
            .ok_or(JournalPolicyError::CannotUndoAtRoot)?;
        self.cursor_node_id = pid;
        if let Some(p) = self.nodes.get(&pid) {
            self.active_branch_id = p.branch_id;
        }
        Ok(pid)
    }

    pub fn checkout_node(&mut self, target: u64) -> Result<u64, JournalPolicyError> {
        self.ensure_no_open_tx()?;
        let bid = self
            .nodes
            .get(&target)
            .ok_or(JournalPolicyError::NodeNotFound(target))?
            .branch_id;
        (self.cursor_node_id, self.active_branch_id) = (target, bid);
        self.branch_touched.insert(bid, self.last_ts);
        Ok(target)
    }

    pub fn mark_save_point(&mut self) -> Result<u64, JournalPolicyError> {
        let (sp, cid) = (alloc_id(&mut self.ids[4]), self.cursor_node_id);
        let n = self
            .nodes
            .get_mut(&cid)
            .ok_or(JournalPolicyError::NodeNotFound(cid))?;
        n.save_point_id = Some(sp);
        Ok(sp)
    }

    pub fn lineage_to_root(&self, nid: u64) -> Result<Vec<u64>, JournalPolicyError> {
        if !self.nodes.contains_key(&nid) {
            return Err(JournalPolicyError::NodeNotFound(nid));
        }
        let (mut chain, mut seen, mut cur) = (Vec::new(), BTreeSet::new(), Some(nid));
        while let Some(cid) = cur {
            if !seen.insert(cid) {
                break;
            }
            chain.push(cid);
            cur = self.nodes.get(&cid).and_then(|n| n.parent_id);
        }
        chain.reverse();
        Ok(chain)
    }

    pub fn active_lineage(&self) -> Vec<u64> {
        self.lineage_to_root(self.cursor_node_id)
            .map_or_else(|_| vec![ROOT_NODE_ID], |c| c)
    }

    pub fn evaluate_checkpoint_need(&self, now_ms: u64) -> CheckpointDecision {
        use CheckpointDecision as D;
        use CheckpointTriggerReason as R;
        let cp = &self.config.checkpoint;
        let req = |reason| D::Required { reason };
        let def = |c, b, e| D::Deferred {
            commands_since_last: c,
            bytes_since_last: b,
            elapsed_ms: e,
        };
        if let Some(cur) = self.nodes.get(&self.cursor_node_id) {
            if cur.checkpoint_id.is_some() {
                return def(0, 0, 0);
            }
            if cur.save_point_id.is_some() {
                return req(R::ExplicitSavePoint);
            }
            if cp.always_on_structural_barrier
                && matches!(
                    cur.command.as_ref().map(|c| c.kind),
                    Some(
                        CommandKind::TrackRoutingChange
                            | CommandKind::TempoMapEdit
                            | CommandKind::BulkStructuralRefactor
                    )
                )
            {
                return req(R::StructuralBarrier);
            }
        }
        let el = now_ms.saturating_sub(self.last_cp_ts);
        if self.cmds_since_cp >= cp.interval_commands {
            req(R::CommandIntervalReached)
        } else if self.bytes_since_cp >= cp.interval_bytes {
            req(R::ByteIntervalReached)
        } else if self.cmds_since_cp > 0 && el >= cp.interval_ms {
            req(R::TimeIntervalReached)
        } else {
            def(self.cmds_since_cp, self.bytes_since_cp, el)
        }
    }

    pub fn create_checkpoint(
        &mut self,
        raw_bytes: u64,
        hash: u64,
        ts: u64,
        pinned: bool,
    ) -> Result<CheckpointRecord, JournalPolicyError> {
        if raw_bytes == 0 {
            return Err(JournalPolicyError::InvalidPayloadSize(0));
        }
        self.advance_ts(ts)?;
        let anchor = self.cursor_node_id;
        let folded = self
            .nodes
            .get(&anchor)
            .and_then(|n| n.command.as_ref())
            .is_some_and(|c| c.storage_tier == StorageTier::FoldedSummary);
        if !self.nodes.contains_key(&anchor) || folded {
            return Err(JournalPolicyError::CheckpointAnchorInvalid(anchor));
        }
        let ratio = u64::from(self.config.checkpoint.compression_ratio_permille);
        let comp = raw_bytes
            .saturating_mul(ratio)
            .saturating_add(999)
            .saturating_div(1000)
            .max(1);
        let cp_id = alloc_id(&mut self.ids[3]);
        let tx = self.tx_stack.last().map_or(0, |t| t.0);
        self.push_wal(WalRecordKind::CheckpointSeal, anchor, tx, hash);
        let rec = CheckpointRecord {
            checkpoint_id: cp_id,
            anchor_node_id: anchor,
            compressed_bytes: comp,
            state_hash_fnv64: hash,
            pinned,
        };
        if let Some(old) = self.nodes.get(&anchor).and_then(|n| n.checkpoint_id) {
            self.detach_cp(old);
        }
        if let Some(n) = self.nodes.get_mut(&anchor) {
            n.checkpoint_id = Some(cp_id);
        }
        self.checkpoints.insert(cp_id, rec.clone());
        add_u64(&mut self.disk_bytes, comp);
        (self.cmds_since_cp, self.bytes_since_cp, self.last_cp_ts) = (0, 0, ts);
        let lim = self.config.checkpoint.max_retained_checkpoints;
        if self.checkpoints.len() > lim {
            for id in self.reclaimable_cps(None) {
                if self.checkpoints.len() <= lim {
                    break;
                }
                self.detach_cp(id);
            }
        }
        Ok(rec)
    }

    fn reclaimable_cps(&self, aset: Option<&BTreeSet<u64>>) -> Vec<u64> {
        let last = self.checkpoints.keys().next_back().copied();
        let multi = self.checkpoints.len() > 2;
        self.checkpoints
            .values()
            .filter(|c| {
                !c.pinned
                    && Some(c.checkpoint_id) != last
                    && self
                        .nodes
                        .get(&c.anchor_node_id)
                        .is_none_or(|n| !n.pinned && n.save_point_id.is_none())
                    && aset.is_none_or(|s| !s.contains(&c.anchor_node_id) || multi)
            })
            .map(|c| c.checkpoint_id)
            .collect()
    }

    pub fn build_reconstruction_plan(
        &self,
        target: u64,
    ) -> Result<ReconstructionPlan, JournalPolicyError> {
        let lin = self.lineage_to_root(target)?;
        let found = lin.iter().enumerate().rev().find_map(|(i, nid)| {
            let cp = self.nodes.get(nid).and_then(|n| n.checkpoint_id)?;
            self.checkpoints.contains_key(&cp).then_some((i, cp))
        });
        let (base_idx, base_cp) = found.map_or((0, None), |(i, c)| (i, Some(c)));
        let replay_node_ids: Vec<u64> = lin.into_iter().skip(base_idx + 1).collect();
        let total_replay_bytes = replay_node_ids
            .iter()
            .filter_map(|id| self.nodes.get(id)?.command.as_ref())
            .fold(0u64, |a, c| a.saturating_add(c.original_payload_bytes));
        Ok(ReconstructionPlan {
            base_checkpoint_id: base_cp,
            replay_node_ids,
            total_replay_bytes,
            uses_checkpoint: base_cp.is_some(),
        })
    }

    pub fn list_branches(&self, now_ms: u64) -> Vec<BranchSummary> {
        let aset: BTreeSet<u64> = self.active_lineage().into_iter().collect();
        let mut by_b: BTreeMap<u64, Vec<&HistoryNode>> = BTreeMap::new();
        for n in self.nodes.values().filter(|n| n.node_id != ROOT_NODE_ID) {
            by_b.entry(n.branch_id).or_default().push(n);
        }
        let bp = &self.config.branch_prune;
        by_b.into_iter()
            .filter_map(|(bid, list)| {
                let tip = list
                    .iter()
                    .max_by_key(|n| n.depth)
                    .map_or(ROOT_NODE_ID, |n| n.node_id);
                let active = bid == self.active_branch_id || aset.contains(&tip);
                let rel: Vec<&HistoryNode> = list
                    .into_iter()
                    .filter(|n| active || !aset.contains(&n.node_id))
                    .collect();
                if rel.is_empty() {
                    return None;
                }
                let bytes = rel
                    .iter()
                    .filter_map(|n| n.command.as_ref())
                    .fold(0u64, |a, c| {
                        a.saturating_add(c.memory_bytes.saturating_add(c.disk_bytes))
                    });
                let pinned = rel.iter().any(|n| n.pinned);
                let saved = rel.iter().any(|n| n.save_point_id.is_some());
                let ts = self.branch_touched.get(&bid).copied().map_or(0, |t| t);
                let prot = active
                    || (bp.preserve_pinned_branches && pinned)
                    || (bp.preserve_save_points && saved);
                let score = if prot {
                    0
                } else {
                    ((now_ms.saturating_sub(ts) / 1000) * 10)
                        .saturating_add(bytes / 1024)
                        .saturating_add(rel.len() as u64)
                        .max(1)
                };
                Some(BranchSummary(bid, rel.len(), ts, active, prot, score))
            })
            .collect()
    }

    pub fn prune_inactive_branches(
        &mut self,
        now_ms: u64,
        force: bool,
    ) -> Result<BranchPruneReport, JournalPolicyError> {
        self.advance_ts(now_ms)?;
        let bp = self.config.branch_prune.clone();
        let all = self.list_branches(now_ms);
        let (mut rem_b, mut rem_n, mut recent, mut cands) =
            (all.len(), 0usize, Vec::new(), Vec::new());
        let mut rep = BranchPruneReport::default();
        for b in &all {
            if !b.3 {
                rem_n += b.1;
                recent.push((b.2, b.0));
                if b.4 {
                    rep.skipped_protected_branches += 1;
                } else {
                    cands.push(b);
                }
            }
        }
        recent.sort_by(|a, b| b.cmp(a));
        let keep: BTreeSet<u64> = recent
            .into_iter()
            .take(bp.protected_recent_branches)
            .map(|x| x.1)
            .collect();
        cands.sort_by(|a, b| b.5.cmp(&a.5).then(a.2.cmp(&b.2)).then(a.0.cmp(&b.0)));
        for c in cands {
            let exp = now_ms.saturating_sub(c.2) >= bp.inactive_branch_ttl_ms;
            let over = rem_b > bp.max_branches || rem_n > bp.max_inactive_branch_nodes;
            if (keep.contains(&c.0) || (!exp && !over)) && !force {
                continue;
            }
            let (rn, rm, rd) = self.prune_branch_internal(c.0);
            if rn > 0 {
                rep.pruned_branch_ids.push(c.0);
                rep.pruned_node_count += rn;
                add_u64(&mut rep.reclaimed_memory_bytes, rm);
                add_u64(&mut rep.reclaimed_disk_bytes, rd);
                (rem_b, rem_n) = (rem_b.saturating_sub(1), rem_n.saturating_sub(rn));
            }
        }
        Ok(rep)
    }

    fn prune_branch_internal(&mut self, bid: u64) -> (usize, u64, u64) {
        let aset: BTreeSet<u64> = self.active_lineage().into_iter().collect();
        let (mut to_rm, mut q) = (BTreeSet::new(), VecDeque::new());
        for n in self.nodes.values() {
            if n.branch_id == bid && n.node_id != ROOT_NODE_ID && !aset.contains(&n.node_id) {
                q.push_back(n.node_id);
            }
        }
        while let Some(nid) = q.pop_front() {
            if !aset.contains(&nid)
                && to_rm.insert(nid)
                && let Some(n) = self.nodes.get(&nid)
            {
                q.extend(n.children.iter().copied());
            }
        }
        let bp = &self.config.branch_prune;
        for &id in &to_rm {
            if let Some(n) = self.nodes.get(&id)
                && ((bp.preserve_pinned_branches && n.pinned)
                    || (bp.preserve_save_points && n.save_point_id.is_some()))
            {
                return (0, 0, 0);
            }
        }
        let (mut mem, mut disk, mut cnt) = (0u64, 0u64, 0usize);
        for &nid in to_rm.iter().rev() {
            if let Some((m, d)) = self.evict_node(nid) {
                cnt += 1;
                (mem, disk) = (mem.saturating_add(m), disk.saturating_add(d));
            }
        }
        if cnt > 0 {
            self.branch_touched.remove(&bid);
            let h = compute_fnv1a_64(&bid.to_le_bytes());
            self.push_wal(WalRecordKind::BranchPruneMarker, ROOT_NODE_ID, 0, h);
        }
        (cnt, mem, disk)
    }

    pub fn resource_usage(&self) -> ResourceUsageSnapshot {
        let folded_node_count = self.nodes.values().filter(|n| matches!(n.command.as_ref(), Some(c) if c.storage_tier == StorageTier::FoldedSummary)).count();
        ResourceUsageSnapshot {
            memory_bytes: self.mem_bytes,
            disk_bytes: self.disk_bytes,
            folded_node_count,
            watermark_level: self.watermark(),
        }
    }

    pub fn run_compaction_step(
        &mut self,
        now_ms: u64,
    ) -> Result<CompactionStepReport, JournalPolicyError> {
        use {CompactionAction as A, CompactionPhase as P, WatermarkLevel as W};
        self.advance_ts(now_ms)?;
        let wb = self.watermark();
        let mut r = CompactionStepReport {
            phase_after: self.phase,
            watermark_before: wb,
            watermark_after: wb,
            ..Default::default()
        };
        if wb == W::Normal {
            (self.phase, r.phase_after) = (P::Idle, P::Idle);
            return Ok(r);
        }
        let w = self.config.watermark.clone();
        let cap = w.compaction_batch_limit;
        let hard = matches!(wb, W::MemoryHard | W::DiskHard | W::DualHardEmergency);
        if !hard
            && self
                .last_compact_ts
                .is_some_and(|t| now_ms.saturating_sub(t) < w.cooldown_ms)
        {
            (self.phase, r.phase_after) = (P::Cooldown, P::Cooldown);
            return Ok(r);
        }
        let active = self.active_lineage();
        let tn = w.min_active_tail_nodes;
        let tail: BTreeSet<u64> = active.iter().rev().take(tn).copied().collect();
        if matches!(wb, W::MemorySoft | W::MemoryHard | W::DualHardEmergency) {
            self.phase = P::SpillingColdDeltas;
            let mut cands = Vec::new();
            for n in self.nodes.values() {
                if let Some(c) = n.command.as_ref()
                    && n.node_id != ROOT_NODE_ID
                    && !tail.contains(&n.node_id)
                    && c.storage_tier == StorageTier::HotMemory
                    && c.memory_bytes > 0
                    && (hard || now_ms.saturating_sub(c.last_updated_ms) >= w.cold_spill_age_ms)
                {
                    cands.push((c.last_updated_ms, n.node_id));
                }
            }
            cands.sort_unstable();
            for (_, nid) in cands {
                if r.actions.len() >= cap || self.mem_bytes < w.memory_soft_bytes {
                    break;
                }
                if let Some(c) = self.nodes.get_mut(&nid).and_then(|n| n.command.as_mut()) {
                    let mv = c.memory_bytes;
                    (c.memory_bytes, c.storage_tier) = (0, StorageTier::ColdDisk);
                    c.disk_bytes = c.disk_bytes.saturating_add(mv);
                    self.mem_bytes = self.mem_bytes.saturating_sub(mv);
                    self.disk_bytes = self.disk_bytes.saturating_add(mv);
                    r.reclaimed_memory_bytes = r.reclaimed_memory_bytes.saturating_add(mv);
                    r.spilled_to_disk_bytes = r.spilled_to_disk_bytes.saturating_add(mv);
                    r.actions.push(A::SpillNodeToDisk(nid, mv));
                }
            }
        }
        if r.actions.len() < cap && self.watermark() != W::Normal {
            self.phase = P::PruningInactiveBranches;
            let mut bs: Vec<BranchSummary> = self
                .list_branches(now_ms)
                .into_iter()
                .filter(|b| !b.3 && !b.4)
                .collect();
            bs.sort_by(|a, b| b.5.cmp(&a.5).then_with(|| a.0.cmp(&b.0)));
            for b in bs {
                if r.actions.len() >= cap || self.watermark() == W::Normal {
                    break;
                }
                let (rn, rm, rd) = self.prune_branch_internal(b.0);
                if rn > 0 {
                    r.reclaimed_memory_bytes = r.reclaimed_memory_bytes.saturating_add(rm);
                    r.reclaimed_disk_bytes = r.reclaimed_disk_bytes.saturating_add(rd);
                    r.actions.push(A::PruneBranch(b.0, rn, rm, rd));
                }
            }
        }
        if r.actions.len() < cap && self.watermark() != W::Normal {
            self.phase = P::FoldingPreCheckpointChain;
            let pos = active.iter().rposition(|id| {
                self.nodes
                    .get(id)
                    .and_then(|n| n.checkpoint_id)
                    .is_some_and(|c| self.checkpoints.contains_key(&c))
            });
            for &nid in active.iter().take(pos.map_or(0, |p| p)) {
                if r.actions.len() >= cap || self.watermark() == W::Normal {
                    break;
                }
                if nid == ROOT_NODE_ID || tail.contains(&nid) {
                    continue;
                }
                if let Some(n) = self.nodes.get_mut(&nid)
                    && !n.pinned
                    && n.save_point_id.is_none()
                    && n.checkpoint_id.is_none()
                    && n.children.len() <= 1
                    && let Some(c) = n.command.as_mut()
                    && c.storage_tier != StorageTier::FoldedSummary
                    && (c.memory_bytes > 0 || c.disk_bytes > 0)
                {
                    let (rm, rd) = (c.memory_bytes, c.disk_bytes);
                    (c.memory_bytes, c.disk_bytes, c.storage_tier) =
                        (0, 0, StorageTier::FoldedSummary);
                    self.mem_bytes = self.mem_bytes.saturating_sub(rm);
                    self.disk_bytes = self.disk_bytes.saturating_sub(rd);
                    r.reclaimed_memory_bytes = r.reclaimed_memory_bytes.saturating_add(rm);
                    r.reclaimed_disk_bytes = r.reclaimed_disk_bytes.saturating_add(rd);
                    r.folded_nodes += 1;
                    r.actions.push(A::FoldPreCheckpointNode(nid, rm, rd));
                }
            }
        }
        let wm = self.watermark();
        if r.actions.len() < cap && matches!(wm, W::DiskSoft | W::DiskHard | W::DualHardEmergency) {
            self.phase = P::ReclaimingOrphanCheckpoints;
            let aset: BTreeSet<u64> = active.iter().copied().collect();
            for id in self.reclaimable_cps(Some(&aset)) {
                if r.actions.len() >= cap
                    || self.checkpoints.len() <= 1
                    || self.watermark() == W::Normal
                {
                    break;
                }
                let rd = self.detach_cp(id);
                if rd > 0 {
                    add_u64(&mut r.reclaimed_disk_bytes, rd);
                    r.actions.push(A::ReclaimCheckpoint(id, rd));
                }
            }
        }
        r.watermark_after = self.watermark();
        self.phase = if r.actions.is_empty() {
            P::BlockedAllProtected
        } else {
            self.last_compact_ts = Some(now_ms);
            let h = compute_fnv1a_64(&(r.actions.len() as u64).to_le_bytes());
            self.push_wal(WalRecordKind::CompactionMarker, self.cursor_node_id, 0, h);
            if r.watermark_after == W::Normal {
                P::Idle
            } else {
                P::Cooldown
            }
        };
        r.phase_after = self.phase;
        Ok(r)
    }

    pub fn verify_wal_chain(&self) -> Result<u64, JournalPolicyError> {
        let (mut prev, mut lsn) = (FNV1A_OFFSET_BASIS, 1u64);
        for f in &self.wal {
            validate_wal_frame(f, lsn, prev)?;
            (prev, lsn) = (f.frame_checksum, lsn + 1);
        }
        Ok(prev)
    }

    pub fn compute_state_digest(&self) -> u64 {
        let s = [
            self.cursor_node_id,
            self.active_branch_id,
            self.mem_bytes,
            self.disk_bytes,
        ];
        let mut h = s.into_iter().fold(FNV1A_OFFSET_BASIS, fnv1a_u64);
        for (&nid, n) in &self.nodes {
            h = fnv1a_extend(
                [nid, n.branch_id, n.depth].into_iter().fold(h, fnv1a_u64),
                &[u8::from(n.pinned)],
            );
            if let Some(c) = n.command.as_ref() {
                h = fnv1a_extend(h, &[c.kind as u8, c.storage_tier as u8]);
                h = fnv1a_extend(fnv1a_u64(h, c.payload_hash), &c.merged_steps.to_le_bytes());
            }
        }
        for (&id, cp) in &self.checkpoints {
            h = fnv1a_u64(fnv1a_u64(h, id), cp.state_hash_fnv64);
        }
        fnv1a_u64(h, self.last_wal_checksum)
    }

    pub fn run_deterministic_audit(&self) -> JournalAuditReport {
        let (mut findings, mut mem, mut disk) = (Vec::new(), 0u64, 0u64);
        let mut err = |nid, msg| findings.push(AuditFinding(true, nid, msg));
        for (&nid, n) in &self.nodes {
            let p_ok = n
                .parent_id
                .and_then(|p| self.nodes.get(&p))
                .is_some_and(|p| p.children.contains(&nid));
            if nid != ROOT_NODE_ID && !p_ok {
                err(Some(nid), format!("节点 {} 拓扑不一致", nid));
            }
            if let Some(c) = n.command.as_ref() {
                mem = mem.saturating_add(c.memory_bytes);
                disk = disk.saturating_add(c.disk_bytes);
            }
        }
        for (&id, cp) in &self.checkpoints {
            disk = disk.saturating_add(cp.compressed_bytes);
            if !self
                .nodes
                .get(&cp.anchor_node_id)
                .is_some_and(|n| n.checkpoint_id == Some(id))
            {
                err(Some(cp.anchor_node_id), format!("检查点 {} 锚定不一致", id));
            }
        }
        let (mut seen, mut q) = (BTreeSet::new(), VecDeque::from([ROOT_NODE_ID]));
        while let Some(nid) = q.pop_front() {
            if !seen.insert(nid) {
                err(Some(nid), format!("节点 {} 存在环路", nid));
            } else if let Some(n) = self.nodes.get(&nid) {
                q.extend(n.children.iter().copied());
            }
        }
        let cur = self.cursor_node_id;
        if !seen.contains(&cur) || seen.len() != self.nodes.len() {
            err(Some(cur), String::from("存在孤立节点或游标越界"));
        }
        if mem != self.mem_bytes || disk != self.disk_bytes {
            let m = format!(
                "资源记账漂移：{}/{} {}/{}",
                self.mem_bytes, mem, self.disk_bytes, disk
            );
            err(None, m);
        }
        if let Err(e) = self.verify_wal_chain() {
            err(None, format!("预写日志校验失败：{}", e));
        }
        if !self.tx_stack.is_empty() {
            let msg = format!("存在 {} 层未提交事务", self.tx_stack.len());
            findings.push(AuditFinding(false, Some(cur), msg));
        }
        JournalAuditReport {
            passed: !findings.iter().any(|f| f.0),
            verified_memory_bytes: mem,
            verified_disk_bytes: disk,
            state_digest_fnv64: self.compute_state_digest(),
            findings,
        }
    }
}
