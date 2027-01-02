use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const FRAME_HEADER_BYTES: u64 = 48;
const SNAPSHOT_OVERHEAD_BYTES: u64 = 128;
const SNAPSHOT_ENTITY_RECORD_BYTES: u64 = 24;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const CRC32_POLY: u32 = 0xedb88320;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WalOpKind {
    TrackInsert,
    TrackRemove,
    ClipEdit,
    AutomationPoint,
    PluginParam,
    MixerRouting,
    MarkerUpdate,
}

impl WalOpKind {
    pub fn opcode(self) -> u8 {
        match self {
            Self::TrackInsert => 1,
            Self::TrackRemove => 2,
            Self::ClipEdit => 3,
            Self::AutomationPoint => 4,
            Self::PluginParam => 5,
            Self::MixerRouting => 6,
            Self::MarkerUpdate => 7,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::TrackInsert => "新增轨道",
            Self::TrackRemove => "删除轨道",
            Self::ClipEdit => "片段编辑",
            Self::AutomationPoint => "自动化曲线节点",
            Self::PluginParam => "插件参数变更",
            Self::MixerRouting => "混音路由变更",
            Self::MarkerUpdate => "工程标记更新",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameIntegrityState {
    Complete,
    TornTail,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WalFrame {
    pub lsn: u64,
    pub timestamp_ms: u64,
    pub op_kind: WalOpKind,
    pub entity_id: u64,
    pub payload_bytes: u32,
    pub payload_digest: u64,
    pub crc32: u32,
    pub frame_state: FrameIntegrityState,
}

impl WalFrame {
    pub fn new(
        lsn: u64,
        timestamp_ms: u64,
        op_kind: WalOpKind,
        entity_id: u64,
        payload: &[u8],
    ) -> Self {
        let payload_bytes = match u32::try_from(payload.len()) {
            Ok(value) => value,
            Err(_) => u32::MAX,
        };
        let payload_digest = compute_payload_digest(payload);
        let crc32 = compute_frame_crc32(
            lsn,
            timestamp_ms,
            op_kind,
            entity_id,
            payload_bytes,
            payload_digest,
        );
        Self {
            lsn,
            timestamp_ms,
            op_kind,
            entity_id,
            payload_bytes,
            payload_digest,
            crc32,
            frame_state: FrameIntegrityState::Complete,
        }
    }

    pub fn computed_crc32(&self) -> u32 {
        compute_frame_crc32(
            self.lsn,
            self.timestamp_ms,
            self.op_kind,
            self.entity_id,
            self.payload_bytes,
            self.payload_digest,
        )
    }

    pub fn verify_checksum(&self) -> bool {
        self.crc32 == self.computed_crc32()
    }

    pub fn serialized_size_bytes(&self) -> u64 {
        FRAME_HEADER_BYTES.saturating_add(u64::from(self.payload_bytes))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckpointTriggerReason {
    FrameCountThreshold,
    WalByteThreshold,
    TimeIntervalThreshold,
    ManualFlush,
}

impl CheckpointTriggerReason {
    pub fn label(self) -> &'static str {
        match self {
            Self::FrameCountThreshold => "日志帧数达到检查点阈值",
            Self::WalByteThreshold => "日志体积达到检查点阈值",
            Self::TimeIntervalThreshold => "时间间隔达到检查点阈值",
            Self::ManualFlush => "显式手动触发检查点刷盘",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CheckpointPolicy {
    pub max_frames_since_checkpoint: usize,
    pub max_wal_bytes_since_checkpoint: u64,
    pub max_interval_ms: u64,
    pub min_retained_tail_frames: usize,
}

impl CheckpointPolicy {
    pub fn validate(&self) -> Result<(), WalCheckpointError> {
        if self.max_frames_since_checkpoint == 0 {
            return Err(WalCheckpointError::InvalidPolicy {
                detail: String::from("检查点触发帧数阈值必须大于零"),
            });
        }
        if self.max_wal_bytes_since_checkpoint == 0 {
            return Err(WalCheckpointError::InvalidPolicy {
                detail: String::from("检查点触发字节阈值必须大于零"),
            });
        }
        if self.max_interval_ms == 0 {
            return Err(WalCheckpointError::InvalidPolicy {
                detail: String::from("检查点时间间隔阈值必须大于零"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RingRetentionPolicy {
    pub max_retained_epochs: usize,
    pub promote_oldest_to_full_baseline: bool,
}

impl RingRetentionPolicy {
    pub fn validate(&self) -> Result<(), WalCheckpointError> {
        if self.max_retained_epochs == 0 {
            return Err(WalCheckpointError::InvalidPolicy {
                detail: String::from("环形快照最大保留世代数必须至少为 1"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiskQuotaBudget {
    pub max_total_bytes: u64,
    pub max_wal_bytes: u64,
    pub max_snapshots_bytes: u64,
    pub warning_ratio_permille: u16,
}

impl DiskQuotaBudget {
    pub fn validate(&self) -> Result<(), WalCheckpointError> {
        if self.max_total_bytes == 0 || self.max_wal_bytes == 0 || self.max_snapshots_bytes == 0 {
            return Err(WalCheckpointError::InvalidPolicy {
                detail: String::from("磁盘配额上限均必须大于零"),
            });
        }
        if self.max_wal_bytes > self.max_total_bytes
            || self.max_snapshots_bytes > self.max_total_bytes
        {
            return Err(WalCheckpointError::InvalidPolicy {
                detail: String::from("子项配额上限不得超过总配额上限"),
            });
        }
        if self.warning_ratio_permille == 0 || self.warning_ratio_permille > 1000 {
            return Err(WalCheckpointError::InvalidPolicy {
                detail: String::from("配额预警比例千分比必须在 1 至 1000 之间"),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CheckpointRecord {
    pub snapshot_epoch: u64,
    pub base_epoch: Option<u64>,
    pub checkpoint_lsn: u64,
    pub created_at_ms: u64,
    pub delta_entity_count: usize,
    pub snapshot_bytes: u64,
    pub state_digest: u64,
    pub trigger_reason: CheckpointTriggerReason,
    pub entity_snapshot: BTreeMap<u64, u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WalTruncationWatermark {
    pub safe_truncate_lsn: u64,
    pub reclaimed_frames: usize,
    pub reclaimed_bytes: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuotaUsageReport {
    pub wal_bytes: u64,
    pub snapshots_bytes: u64,
    pub total_bytes: u64,
    pub remaining_total_bytes: u64,
    pub utilization_permille: u16,
    pub near_limit: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RecoveryDiagnosticCode {
    BaselineSnapshotLoaded,
    WalFramesReplayed,
    TornTailTruncated,
    ChecksumMismatchDetected,
    LsnGapDetected,
    MidLogTornFrameDetected,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryDiagnostic {
    pub code: RecoveryDiagnosticCode,
    pub lsn: Option<u64>,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DryRunRecoveryPlan {
    pub base_snapshot_epoch: Option<u64>,
    pub base_checkpoint_lsn: u64,
    pub recovered_lsn: u64,
    pub replayed_frame_count: usize,
    pub truncated_torn_tail_count: usize,
    pub corrupted_lsns: BTreeSet<u64>,
    pub recovered_entities: BTreeMap<u64, u64>,
    pub recovered_state_digest: u64,
    pub is_clean_recovery: bool,
    pub diagnostics: Vec<RecoveryDiagnostic>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WalCheckpointError {
    InvalidPolicy {
        detail: String,
    },
    WalQuotaExceeded {
        required_bytes: u64,
        max_wal_bytes: u64,
    },
    SnapshotQuotaExceeded {
        required_bytes: u64,
        max_snapshots_bytes: u64,
    },
    TotalQuotaExceeded {
        required_bytes: u64,
        max_total_bytes: u64,
    },
    ChecksumMismatch {
        lsn: u64,
        recorded_crc: u32,
        computed_crc: u32,
    },
    NonMonotonicLsn {
        previous_lsn: u64,
        observed_lsn: u64,
    },
    MidLogTornFrame {
        lsn: u64,
    },
    NoPendingChangesForCheckpoint,
}

impl fmt::Display for WalCheckpointError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy { detail } => {
                write!(f, "自动保存策略参数非法: {detail}")
            }
            Self::WalQuotaExceeded {
                required_bytes,
                max_wal_bytes,
            } => write!(
                f,
                "预写日志体积超出配额上限: 需占用 {required_bytes} 字节，上限 {max_wal_bytes} 字节"
            ),
            Self::SnapshotQuotaExceeded {
                required_bytes,
                max_snapshots_bytes,
            } => write!(
                f,
                "多世代检查点快照体积超出配额上限: 需占用 {required_bytes} 字节，上限 {max_snapshots_bytes} 字节"
            ),
            Self::TotalQuotaExceeded {
                required_bytes,
                max_total_bytes,
            } => write!(
                f,
                "自动保存总磁盘占用超出配额上限: 需占用 {required_bytes} 字节，上限 {max_total_bytes} 字节"
            ),
            Self::ChecksumMismatch {
                lsn,
                recorded_crc,
                computed_crc,
            } => write!(
                f,
                "日志帧校验和不匹配（序号 {lsn}）: 记录值 {recorded_crc:#010x}，计算值 {computed_crc:#010x}"
            ),
            Self::NonMonotonicLsn {
                previous_lsn,
                observed_lsn,
            } => write!(
                f,
                "日志序列号不连续或非单调: 上一序号 {previous_lsn}，当前读取序号 {observed_lsn}"
            ),
            Self::MidLogTornFrame { lsn } => {
                write!(
                    f,
                    "在非尾部位置检测到撕裂日志帧（序号 {lsn}），阻断自动回滚"
                )
            }
            Self::NoPendingChangesForCheckpoint => {
                write!(f, "当前检查点水位之后不存在待固化变更，无需生成新检查点")
            }
        }
    }
}

impl std::error::Error for WalCheckpointError {}

#[derive(Debug, Clone)]
pub struct AutosaveWalEngine {
    checkpoint_policy: CheckpointPolicy,
    retention_policy: RingRetentionPolicy,
    quota_budget: DiskQuotaBudget,
    next_lsn: u64,
    next_epoch: u64,
    last_checkpoint_lsn: u64,
    last_checkpoint_ms: u64,
    wal_frames: Vec<WalFrame>,
    checkpoints: Vec<CheckpointRecord>,
    active_entities: BTreeMap<u64, u64>,
    dirty_entities_since_checkpoint: BTreeSet<u64>,
}

impl AutosaveWalEngine {
    pub fn new(
        checkpoint_policy: CheckpointPolicy,
        retention_policy: RingRetentionPolicy,
        quota_budget: DiskQuotaBudget,
    ) -> Result<Self, WalCheckpointError> {
        checkpoint_policy.validate()?;
        retention_policy.validate()?;
        quota_budget.validate()?;
        Ok(Self {
            checkpoint_policy,
            retention_policy,
            quota_budget,
            next_lsn: 1,
            next_epoch: 1,
            last_checkpoint_lsn: 0,
            last_checkpoint_ms: 0,
            wal_frames: Vec::new(),
            checkpoints: Vec::new(),
            active_entities: BTreeMap::new(),
            dirty_entities_since_checkpoint: BTreeSet::new(),
        })
    }

    pub fn append_frame(
        &mut self,
        timestamp_ms: u64,
        op_kind: WalOpKind,
        entity_id: u64,
        payload: &[u8],
    ) -> Result<WalFrame, WalCheckpointError> {
        let frame = WalFrame::new(self.next_lsn, timestamp_ms, op_kind, entity_id, payload);
        let projected_wal = self
            .current_wal_bytes()
            .saturating_add(frame.serialized_size_bytes());
        if projected_wal > self.quota_budget.max_wal_bytes {
            return Err(WalCheckpointError::WalQuotaExceeded {
                required_bytes: projected_wal,
                max_wal_bytes: self.quota_budget.max_wal_bytes,
            });
        }
        let projected_total = projected_wal.saturating_add(self.current_snapshots_bytes());
        if projected_total > self.quota_budget.max_total_bytes {
            return Err(WalCheckpointError::TotalQuotaExceeded {
                required_bytes: projected_total,
                max_total_bytes: self.quota_budget.max_total_bytes,
            });
        }
        self.next_lsn = self.next_lsn.saturating_add(1);
        apply_frame_to_entities(&mut self.active_entities, &frame);
        self.dirty_entities_since_checkpoint.insert(entity_id);
        self.wal_frames.push(frame.clone());
        Ok(frame)
    }

    pub fn should_trigger_checkpoint(&self, now_ms: u64) -> Option<CheckpointTriggerReason> {
        let pending_frames = self.pending_frames_since_checkpoint();
        if pending_frames == 0 {
            return None;
        }
        if pending_frames >= self.checkpoint_policy.max_frames_since_checkpoint {
            return Some(CheckpointTriggerReason::FrameCountThreshold);
        }
        if self.pending_wal_bytes_since_checkpoint()
            >= self.checkpoint_policy.max_wal_bytes_since_checkpoint
        {
            return Some(CheckpointTriggerReason::WalByteThreshold);
        }
        let elapsed = now_ms.saturating_sub(self.last_checkpoint_ms);
        if elapsed >= self.checkpoint_policy.max_interval_ms {
            return Some(CheckpointTriggerReason::TimeIntervalThreshold);
        }
        None
    }

    pub fn commit_incremental_checkpoint(
        &mut self,
        now_ms: u64,
        reason: CheckpointTriggerReason,
    ) -> Result<(CheckpointRecord, WalTruncationWatermark, Vec<u64>), WalCheckpointError> {
        let latest_lsn = self.last_lsn();
        if latest_lsn <= self.last_checkpoint_lsn {
            return Err(WalCheckpointError::NoPendingChangesForCheckpoint);
        }
        let base_epoch = self.checkpoints.last().map(|rec| rec.snapshot_epoch);
        let delta_entity_count = self.dirty_entities_since_checkpoint.len();
        let snapshot_bytes = estimate_snapshot_bytes(
            base_epoch.is_none(),
            &self.active_entities,
            delta_entity_count,
        );
        let state_digest = compute_state_digest(&self.active_entities);

        let record = CheckpointRecord {
            snapshot_epoch: self.next_epoch,
            base_epoch,
            checkpoint_lsn: latest_lsn,
            created_at_ms: now_ms,
            delta_entity_count,
            snapshot_bytes,
            state_digest,
            trigger_reason: reason,
            entity_snapshot: self.active_entities.clone(),
        };

        let mut candidate_checkpoints = self.checkpoints.clone();
        candidate_checkpoints.push(record.clone());
        let mut evicted_epochs = Vec::new();
        while candidate_checkpoints.len() > self.retention_policy.max_retained_epochs {
            let removed = candidate_checkpoints.remove(0);
            evicted_epochs.push(removed.snapshot_epoch);
            if removed.base_epoch.is_none()
                && self.retention_policy.promote_oldest_to_full_baseline
                && let Some(first) = candidate_checkpoints.first_mut()
            {
                first.base_epoch = None;
                first.snapshot_bytes = estimate_snapshot_bytes(
                    true,
                    &first.entity_snapshot,
                    first.entity_snapshot.len(),
                );
            }
        }

        let projected_snapshots_bytes: u64 =
            candidate_checkpoints.iter().map(|c| c.snapshot_bytes).sum();
        if projected_snapshots_bytes > self.quota_budget.max_snapshots_bytes {
            return Err(WalCheckpointError::SnapshotQuotaExceeded {
                required_bytes: projected_snapshots_bytes,
                max_snapshots_bytes: self.quota_budget.max_snapshots_bytes,
            });
        }

        let keep_tail = self.checkpoint_policy.min_retained_tail_frames;
        let retain_start_idx = self.wal_frames.len().saturating_sub(keep_tail);
        let mut retained_wal_bytes: u64 = 0;
        let mut reclaimed_frames: usize = 0;
        let mut reclaimed_bytes: u64 = 0;
        let mut safe_truncate_lsn = self.last_checkpoint_lsn;

        for (idx, frame) in self.wal_frames.iter().enumerate() {
            if idx < retain_start_idx && frame.lsn <= latest_lsn {
                reclaimed_frames += 1;
                reclaimed_bytes = reclaimed_bytes.saturating_add(frame.serialized_size_bytes());
                safe_truncate_lsn = frame.lsn;
            } else {
                retained_wal_bytes =
                    retained_wal_bytes.saturating_add(frame.serialized_size_bytes());
            }
        }

        let projected_total = projected_snapshots_bytes.saturating_add(retained_wal_bytes);
        if projected_total > self.quota_budget.max_total_bytes {
            return Err(WalCheckpointError::TotalQuotaExceeded {
                required_bytes: projected_total,
                max_total_bytes: self.quota_budget.max_total_bytes,
            });
        }

        self.checkpoints = candidate_checkpoints;
        self.wal_frames
            .retain(|frame| frame.lsn > safe_truncate_lsn);
        self.next_epoch = self.next_epoch.saturating_add(1);
        self.last_checkpoint_lsn = latest_lsn;
        self.last_checkpoint_ms = now_ms;
        self.dirty_entities_since_checkpoint.clear();

        let watermark = WalTruncationWatermark {
            safe_truncate_lsn,
            reclaimed_frames,
            reclaimed_bytes,
        };
        Ok((record, watermark, evicted_epochs))
    }

    pub fn inject_torn_tail_frame(
        &mut self,
        timestamp_ms: u64,
        op_kind: WalOpKind,
        entity_id: u64,
        payload: &[u8],
    ) -> WalFrame {
        let mut frame = WalFrame::new(self.next_lsn, timestamp_ms, op_kind, entity_id, payload);
        frame.frame_state = FrameIntegrityState::TornTail;
        frame.crc32 ^= 0x00ff_00ff;
        self.next_lsn = self.next_lsn.saturating_add(1);
        self.wal_frames.push(frame.clone());
        frame
    }

    pub fn inject_raw_frame_for_fault_test(&mut self, frame: WalFrame) {
        if frame.lsn >= self.next_lsn {
            self.next_lsn = frame.lsn.saturating_add(1);
        }
        self.wal_frames.push(frame);
    }

    pub fn corrupt_frame_checksum(&mut self, target_lsn: u64) -> bool {
        for frame in &mut self.wal_frames {
            if frame.lsn == target_lsn {
                frame.crc32 ^= 0xa5a5_5a5a;
                return true;
            }
        }
        false
    }

    pub fn dry_run_recovery(&self) -> DryRunRecoveryPlan {
        let mut diagnostics = Vec::new();
        let mut corrupted_lsns = BTreeSet::new();
        let mut is_clean_recovery = true;

        let (base_snapshot_epoch, base_checkpoint_lsn, mut recovered_entities) =
            match self.checkpoints.last() {
                Some(cp) => {
                    diagnostics.push(RecoveryDiagnostic {
                        code: RecoveryDiagnosticCode::BaselineSnapshotLoaded,
                        lsn: Some(cp.checkpoint_lsn),
                        message: format!(
                            "已加载第 {} 世代检查点快照，基线水位序号 {}",
                            cp.snapshot_epoch, cp.checkpoint_lsn
                        ),
                    });
                    (
                        Some(cp.snapshot_epoch),
                        cp.checkpoint_lsn,
                        cp.entity_snapshot.clone(),
                    )
                }
                None => (None, 0, BTreeMap::new()),
            };

        let mut recovered_lsn = base_checkpoint_lsn;
        let mut replayed_frame_count: usize = 0;
        let mut truncated_torn_tail_count: usize = 0;

        let tail_torn_start = match self
            .wal_frames
            .iter()
            .rposition(|f| f.frame_state == FrameIntegrityState::Complete)
        {
            Some(idx) => idx + 1,
            None => 0,
        };

        for (idx, frame) in self.wal_frames.iter().enumerate() {
            if frame.lsn <= base_checkpoint_lsn {
                continue;
            }
            if idx >= tail_torn_start && frame.frame_state == FrameIntegrityState::TornTail {
                truncated_torn_tail_count += 1;
                diagnostics.push(RecoveryDiagnostic {
                    code: RecoveryDiagnosticCode::TornTailTruncated,
                    lsn: Some(frame.lsn),
                    message: format!(
                        "检测到尾部撕裂写入帧（序号 {}，操作 {}），预演计划安全截断回滚",
                        frame.lsn,
                        frame.op_kind.label()
                    ),
                });
                continue;
            }
            if frame.frame_state == FrameIntegrityState::TornTail {
                is_clean_recovery = false;
                corrupted_lsns.insert(frame.lsn);
                diagnostics.push(RecoveryDiagnostic {
                    code: RecoveryDiagnosticCode::MidLogTornFrameDetected,
                    lsn: Some(frame.lsn),
                    message: format!(
                        "在日志中间位置发现异常撕裂帧（序号 {}），停止继续重放",
                        frame.lsn
                    ),
                });
                break;
            }
            let target_next_lsn = recovered_lsn.saturating_add(1);
            if frame.lsn != target_next_lsn {
                is_clean_recovery = false;
                corrupted_lsns.insert(frame.lsn);
                diagnostics.push(RecoveryDiagnostic {
                    code: RecoveryDiagnosticCode::LsnGapDetected,
                    lsn: Some(frame.lsn),
                    message: format!(
                        "检测到日志序列号断层或乱序: 预期序号 {}，实际读取序号 {}，停止重放",
                        target_next_lsn, frame.lsn
                    ),
                });
                break;
            }
            if !frame.verify_checksum() {
                is_clean_recovery = false;
                corrupted_lsns.insert(frame.lsn);
                diagnostics.push(RecoveryDiagnostic {
                    code: RecoveryDiagnosticCode::ChecksumMismatchDetected,
                    lsn: Some(frame.lsn),
                    message: format!(
                        "日志帧校验和不匹配（序号 {}）: 记录值 {:#010x}，计算值 {:#010x}，停止重放",
                        frame.lsn,
                        frame.crc32,
                        frame.computed_crc32()
                    ),
                });
                break;
            }
            apply_frame_to_entities(&mut recovered_entities, frame);
            recovered_lsn = frame.lsn;
            replayed_frame_count += 1;
        }

        if replayed_frame_count > 0 {
            diagnostics.push(RecoveryDiagnostic {
                code: RecoveryDiagnosticCode::WalFramesReplayed,
                lsn: Some(recovered_lsn),
                message: format!(
                    "已重放 {} 条有效日志帧，恢复水位推进至序号 {}",
                    replayed_frame_count, recovered_lsn
                ),
            });
        }

        let recovered_state_digest = compute_state_digest(&recovered_entities);
        DryRunRecoveryPlan {
            base_snapshot_epoch,
            base_checkpoint_lsn,
            recovered_lsn,
            replayed_frame_count,
            truncated_torn_tail_count,
            corrupted_lsns,
            recovered_entities,
            recovered_state_digest,
            is_clean_recovery,
            diagnostics,
        }
    }

    pub fn apply_recovery(&mut self) -> Result<DryRunRecoveryPlan, WalCheckpointError> {
        let plan = self.dry_run_recovery();
        if !plan.is_clean_recovery {
            for diag in &plan.diagnostics {
                match diag.code {
                    RecoveryDiagnosticCode::ChecksumMismatchDetected => {
                        if let Some(bad_lsn) = diag.lsn
                            && let Some(frame) = self.wal_frames.iter().find(|f| f.lsn == bad_lsn)
                        {
                            return Err(WalCheckpointError::ChecksumMismatch {
                                lsn: bad_lsn,
                                recorded_crc: frame.crc32,
                                computed_crc: frame.computed_crc32(),
                            });
                        }
                    }
                    RecoveryDiagnosticCode::LsnGapDetected => {
                        if let Some(bad_lsn) = diag.lsn {
                            return Err(WalCheckpointError::NonMonotonicLsn {
                                previous_lsn: plan.recovered_lsn,
                                observed_lsn: bad_lsn,
                            });
                        }
                    }
                    RecoveryDiagnosticCode::MidLogTornFrameDetected => {
                        if let Some(bad_lsn) = diag.lsn {
                            return Err(WalCheckpointError::MidLogTornFrame { lsn: bad_lsn });
                        }
                    }
                    RecoveryDiagnosticCode::BaselineSnapshotLoaded
                    | RecoveryDiagnosticCode::WalFramesReplayed
                    | RecoveryDiagnosticCode::TornTailTruncated => {}
                }
            }
        }

        self.wal_frames.retain(|frame| {
            frame.lsn <= plan.recovered_lsn && frame.frame_state == FrameIntegrityState::Complete
        });
        self.active_entities = plan.recovered_entities.clone();
        self.next_lsn = plan.recovered_lsn.saturating_add(1);
        self.dirty_entities_since_checkpoint.clear();
        for frame in &self.wal_frames {
            if frame.lsn > self.last_checkpoint_lsn {
                self.dirty_entities_since_checkpoint.insert(frame.entity_id);
            }
        }
        Ok(plan)
    }

    pub fn quota_usage(&self) -> QuotaUsageReport {
        let wal_bytes = self.current_wal_bytes();
        let snapshots_bytes = self.current_snapshots_bytes();
        let total_bytes = wal_bytes.saturating_add(snapshots_bytes);
        let remaining_total_bytes = self
            .quota_budget
            .max_total_bytes
            .saturating_sub(total_bytes);
        let utilization_permille = if self.quota_budget.max_total_bytes == 0 {
            1000
        } else {
            let scaled = match total_bytes
                .saturating_mul(1000)
                .checked_div(self.quota_budget.max_total_bytes)
            {
                Some(v) => v,
                None => 0,
            };
            match u16::try_from(scaled.min(1000)) {
                Ok(v) => v,
                Err(_) => 1000,
            }
        };
        let near_limit = utilization_permille >= self.quota_budget.warning_ratio_permille;
        QuotaUsageReport {
            wal_bytes,
            snapshots_bytes,
            total_bytes,
            remaining_total_bytes,
            utilization_permille,
            near_limit,
        }
    }

    pub fn wal_frames(&self) -> &[WalFrame] {
        &self.wal_frames
    }

    pub fn checkpoints(&self) -> &[CheckpointRecord] {
        &self.checkpoints
    }

    pub fn active_entities(&self) -> &BTreeMap<u64, u64> {
        &self.active_entities
    }

    pub fn last_lsn(&self) -> u64 {
        match self.wal_frames.last() {
            Some(frame) => frame.lsn,
            None => self.last_checkpoint_lsn,
        }
    }

    pub fn last_checkpoint_lsn(&self) -> u64 {
        self.last_checkpoint_lsn
    }

    fn current_wal_bytes(&self) -> u64 {
        self.wal_frames
            .iter()
            .map(WalFrame::serialized_size_bytes)
            .sum()
    }

    fn current_snapshots_bytes(&self) -> u64 {
        self.checkpoints.iter().map(|c| c.snapshot_bytes).sum()
    }

    fn pending_frames_since_checkpoint(&self) -> usize {
        self.wal_frames
            .iter()
            .filter(|f| f.lsn > self.last_checkpoint_lsn)
            .count()
    }

    fn pending_wal_bytes_since_checkpoint(&self) -> u64 {
        self.wal_frames
            .iter()
            .filter(|f| f.lsn > self.last_checkpoint_lsn)
            .map(WalFrame::serialized_size_bytes)
            .sum()
    }
}

fn apply_frame_to_entities(entities: &mut BTreeMap<u64, u64>, frame: &WalFrame) {
    match frame.op_kind {
        WalOpKind::TrackRemove => {
            entities.remove(&frame.entity_id);
        }
        WalOpKind::TrackInsert
        | WalOpKind::ClipEdit
        | WalOpKind::AutomationPoint
        | WalOpKind::PluginParam
        | WalOpKind::MixerRouting
        | WalOpKind::MarkerUpdate => {
            entities.insert(frame.entity_id, frame.payload_digest);
        }
    }
}

fn estimate_snapshot_bytes(
    is_full_baseline: bool,
    entities: &BTreeMap<u64, u64>,
    delta_entity_count: usize,
) -> u64 {
    let record_count = if is_full_baseline {
        entities.len()
    } else {
        delta_entity_count.max(1)
    };
    let count_u64 = match u64::try_from(record_count) {
        Ok(value) => value,
        Err(_) => u64::MAX,
    };
    SNAPSHOT_OVERHEAD_BYTES.saturating_add(count_u64.saturating_mul(SNAPSHOT_ENTITY_RECORD_BYTES))
}

pub fn compute_payload_digest(payload: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for &byte in payload {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

pub fn compute_state_digest(entities: &BTreeMap<u64, u64>) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for (&entity_id, &digest) in entities {
        for byte in entity_id.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
        for byte in digest.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV1A_PRIME);
        }
    }
    hash
}

pub fn compute_crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffff_u32;
    for &byte in data {
        crc ^= u32::from(byte);
        let mut bit = 0;
        while bit < 8 {
            if (crc & 1) != 0 {
                crc = (crc >> 1) ^ CRC32_POLY;
            } else {
                crc >>= 1;
            }
            bit += 1;
        }
    }
    !crc
}

fn compute_frame_crc32(
    lsn: u64,
    timestamp_ms: u64,
    op_kind: WalOpKind,
    entity_id: u64,
    payload_bytes: u32,
    payload_digest: u64,
) -> u32 {
    let mut buf = [0_u8; 37];
    buf[0..8].copy_from_slice(&lsn.to_le_bytes());
    buf[8..16].copy_from_slice(&timestamp_ms.to_le_bytes());
    buf[16] = op_kind.opcode();
    buf[17..25].copy_from_slice(&entity_id.to_le_bytes());
    buf[25..29].copy_from_slice(&payload_bytes.to_le_bytes());
    buf[29..37].copy_from_slice(&payload_digest.to_le_bytes());
    compute_crc32(&buf)
}

#[cfg(test)]
mod tests;
