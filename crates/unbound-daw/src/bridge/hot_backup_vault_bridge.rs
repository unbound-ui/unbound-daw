use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use thiserror::Error;
use unbound_daw_core::hot_backup_vault::{
    BackupSlotIntegrity, CrashRecoveryPlan, DEFAULT_RING_SLOT_COUNT, HOT_BACKUP_SCHEMA_V1,
    HOT_BACKUP_VAULT_EXT_KEY, HotBackupError, HotBackupSlotMeta, HotBackupVaultEngine,
    RestoredPayloadBundle, crc32c, fnv1a_64,
};

pub const HOT_BACKUP_BRIDGE_EXT_KEY: &str = HOT_BACKUP_VAULT_EXT_KEY;
pub const HOT_BACKUP_BRIDGE_SCHEMA_V1: u32 = HOT_BACKUP_SCHEMA_V1;
pub const DEFAULT_VAULT_BUDGET_BYTES: u64 = 64 * 1024 * 1024;
pub const MAX_RING_PREVIEW_SLOTS: usize = DEFAULT_RING_SLOT_COUNT;
pub const MAX_WIZARD_AUDIT_ENTRIES: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum HotBackupVaultBridgeError {
    #[error("热备份引擎错误：{0}")]
    Vault(#[from] HotBackupError),
    #[error("当前保险库中没有可用的健康热备份槽位")]
    NoHealthySlotAvailable,
    #[error("目标热备份槽位 {slot_index} 不存在")]
    SlotNotFound { slot_index: u16 },
    #[error("目标热备份槽位 {slot_index} 完整性校验失败且已被隔离")]
    SlotCorrupted { slot_index: u16 },
    #[error(
        "热备份槽位 {slot_index} 的 CRC32C 校验不一致：期望 {expected_crc32c:#010x}，实际 {actual_crc32c:#010x}"
    )]
    Crc32cMismatch {
        slot_index: u16,
        expected_crc32c: u32,
        actual_crc32c: u32,
    },
    #[error(
        "热备份槽位 {slot_index} 的 FNV64 校验不一致：期望 {expected_fnv64:#018x}，实际 {actual_fnv64:#018x}"
    )]
    Fnv64Mismatch {
        slot_index: u16,
        expected_fnv64: u64,
        actual_fnv64: u64,
    },
    #[error("恢复结果载荷哈希校验失败，已阻止覆盖当前工程")]
    RestoredBundleHashMismatch,
    #[error("当前向导状态「{current_phase_zh}」不允许执行操作「{action_zh}」")]
    InvalidWizardTransition {
        current_phase_zh: String,
        action_zh: String,
    },
    #[error("尚未选择需要恢复的目标热备份槽位")]
    NoSlotSelected,
    #[error("尚未完成二次确认，已阻止执行回滚")]
    ConfirmationRequired,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntegrityGateOutcome {
    Verified,
    TailRepaired,
    RejectedCorrupted,
    RejectedHashMismatch,
    RejectedSlotMissing,
}

impl IntegrityGateOutcome {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Verified => "校验通过",
            Self::TailRepaired => "尾帧修复后通过",
            Self::RejectedCorrupted => "已隔离损坏槽位",
            Self::RejectedHashMismatch => "哈希不匹配已阻断",
            Self::RejectedSlotMissing => "槽位不存在",
        }
    }

    #[must_use]
    pub const fn is_pass(self) -> bool {
        matches!(self, Self::Verified | Self::TailRepaired)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct IntegrityGateReport {
    pub slot_index: u16,
    pub generation_seq: u64,
    pub expected_crc32c: Option<u32>,
    pub actual_crc32c: Option<u32>,
    pub expected_fnv64: Option<u64>,
    pub actual_fnv64: Option<u64>,
    pub passed: bool,
    pub outcome: IntegrityGateOutcome,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotBackupSlotEntryVm {
    pub slot_index: u16,
    pub generation_seq: u64,
    pub timestamp_unix_ms: u64,
    pub tx_lsn_start: u64,
    pub tx_lsn_end: u64,
    pub delta_tx_count: u64,
    pub payload_bytes: u64,
    pub payload_crc32c: u32,
    pub payload_fnv64: u64,
    pub integrity: BackupSlotIntegrity,
    pub integrity_label_zh: String,
    pub is_latest_healthy: bool,
    pub is_selected: bool,
    pub is_selectable: bool,
    pub is_pinned: bool,
    pub label_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HotBackupTimelineVm {
    pub shutdown_banner_zh: String,
    pub unclean_shutdown_detected: bool,
    pub total_slots: usize,
    pub capacity_slots: usize,
    pub intact_count: usize,
    pub tail_recovered_count: usize,
    pub corrupted_count: usize,
    pub latest_healthy_slot: Option<u16>,
    pub used_bytes: u64,
    pub max_total_bytes: u64,
    pub usage_percent: u8,
    pub discarded_corrupt_tail_bytes: u64,
    pub recovered_tx_count: u32,
    pub entries: Vec<HotBackupSlotEntryVm>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimePointDiffDirection {
    ForwardFromBaseline,
    BackwardToOlder,
    SamePoint,
    NoBaseline,
}

impl TimePointDiffDirection {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::ForwardFromBaseline => "较基准更新（前向演进）",
            Self::BackwardToOlder => "较基准更早（历史回退）",
            Self::SamePoint => "与基准一致",
            Self::NoBaseline => "无对比基准（独立预览）",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TimePointDiffPreviewVm {
    pub target_slot_index: u16,
    pub target_generation_seq: u64,
    pub baseline_slot_index: Option<u16>,
    pub baseline_generation_seq: Option<u64>,
    pub direction: TimePointDiffDirection,
    pub direction_label_zh: String,
    pub lsn_delta: i128,
    pub payload_bytes_delta: i64,
    pub timestamp_delta_ms: i64,
    pub replayed_tx_count_from_target: u32,
    pub discarded_corrupt_tail_bytes: u64,
    pub crc32c_changed: bool,
    pub fnv64_changed: bool,
    pub requires_confirmation: bool,
    pub summary_zh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VaultRestoreDisposition {
    RollbackActiveSession,
    SaveAsRecoveryCopy,
    KeepCurrentProject,
}

impl VaultRestoreDisposition {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::RollbackActiveSession => "一键回滚并恢复到当前会话",
            Self::SaveAsRecoveryCopy => "另存为新的恢复工程副本",
            Self::KeepCurrentProject => "保留当前原工程不回滚",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum RollbackWizardPhase {
    Idle,
    CrashDetected {
        latest_healthy_slot: Option<u16>,
        recovered_tx_count: u32,
    },
    SlotSelected {
        target_slot_index: u16,
    },
    DiffPreviewed {
        target_slot_index: u16,
        baseline_slot_index: Option<u16>,
    },
    AwaitingConfirmation {
        target_slot_index: u16,
        disposition: VaultRestoreDisposition,
    },
    Completed {
        target_slot_index: u16,
        final_lsn: u64,
        replayed_tx_count: u32,
        message_zh: String,
    },
    Cancelled {
        reason_zh: String,
    },
    Failed {
        reason_zh: String,
    },
}

impl RollbackWizardPhase {
    #[must_use]
    pub const fn label_zh(&self) -> &'static str {
        match self {
            Self::Idle => "待机",
            Self::CrashDetected { .. } => "已检测到异常退出",
            Self::SlotSelected { .. } => "已选择热备份槽位",
            Self::DiffPreviewed { .. } => "已预览时间点差异",
            Self::AwaitingConfirmation { .. } => "等待用户确认回滚",
            Self::Completed { .. } => "已完成恢复",
            Self::Cancelled { .. } => "已取消恢复向导",
            Self::Failed { .. } => "恢复失败",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RollbackReceipt {
    pub target_slot_index: u16,
    pub generation_seq: u64,
    pub final_lsn: u64,
    pub replayed_tx_count: u32,
    pub combined_crc32c: u32,
    pub combined_fnv64: u64,
    pub discarded_corrupt_tail_bytes: u64,
    pub disposition: VaultRestoreDisposition,
    pub preserve_original_file: bool,
    pub message_zh: String,
}

#[must_use]
pub const fn slot_integrity_label_zh(integrity: BackupSlotIntegrity) -> &'static str {
    match integrity {
        BackupSlotIntegrity::VerifiedIntact => "完整可恢复",
        BackupSlotIntegrity::TailTruncatedRecovered => "已自动修复尾帧",
        BackupSlotIntegrity::CorruptedRejected => "已隔离损坏槽",
    }
}

pub fn verify_restored_bundle_hashes(
    bundle: &RestoredPayloadBundle,
    expected_combined_crc32c: u32,
    expected_combined_fnv64: u64,
) -> Result<(), HotBackupVaultBridgeError> {
    if bundle.combined_crc32c != expected_combined_crc32c
        || bundle.combined_fnv64 != expected_combined_fnv64
    {
        return Err(HotBackupVaultBridgeError::RestoredBundleHashMismatch);
    }
    Ok(())
}

#[must_use]
pub fn compute_payload_digests(payload: &[u8]) -> (u32, u64) {
    (crc32c(payload), fnv1a_64(payload))
}

#[derive(Debug, Clone)]
pub struct HotBackupVaultBridge {
    vault: HotBackupVaultEngine,
    pinned_slots: BTreeSet<u16>,
    selected_slot: Option<u16>,
    phase: RollbackWizardPhase,
    last_diff_preview: Option<TimePointDiffPreviewVm>,
    last_receipt: Option<RollbackReceipt>,
    transition_history: Vec<String>,
}

impl HotBackupVaultBridge {
    pub fn new(max_slots: usize, max_total_bytes: u64) -> Result<Self, HotBackupVaultBridgeError> {
        let vault = HotBackupVaultEngine::new(max_slots, max_total_bytes)?;
        Ok(Self {
            vault,
            pinned_slots: BTreeSet::new(),
            selected_slot: None,
            phase: RollbackWizardPhase::Idle,
            last_diff_preview: None,
            last_receipt: None,
            transition_history: Vec::new(),
        })
    }

    pub fn with_defaults() -> Result<Self, HotBackupVaultBridgeError> {
        Self::new(DEFAULT_RING_SLOT_COUNT, DEFAULT_VAULT_BUDGET_BYTES)
    }

    #[must_use]
    pub fn from_vault(vault: HotBackupVaultEngine) -> Self {
        Self {
            vault,
            pinned_slots: BTreeSet::new(),
            selected_slot: None,
            phase: RollbackWizardPhase::Idle,
            last_diff_preview: None,
            last_receipt: None,
            transition_history: Vec::new(),
        }
    }

    #[must_use]
    pub fn vault(&self) -> &HotBackupVaultEngine {
        &self.vault
    }

    pub fn vault_mut(&mut self) -> &mut HotBackupVaultEngine {
        &mut self.vault
    }

    #[must_use]
    pub fn phase(&self) -> &RollbackWizardPhase {
        &self.phase
    }

    #[must_use]
    pub fn selected_slot(&self) -> Option<u16> {
        self.selected_slot
    }

    #[must_use]
    pub fn last_diff_preview(&self) -> Option<&TimePointDiffPreviewVm> {
        self.last_diff_preview.as_ref()
    }

    #[must_use]
    pub fn last_receipt(&self) -> Option<&RollbackReceipt> {
        self.last_receipt.as_ref()
    }

    #[must_use]
    pub fn transition_history(&self) -> &[String] {
        &self.transition_history
    }

    pub fn record_snapshot(
        &mut self,
        generation_seq: u64,
        timestamp_unix_ms: u64,
        payload: &[u8],
        label_zh: &str,
    ) -> Result<HotBackupSlotMeta, HotBackupVaultBridgeError> {
        let meta = self.vault.record_snapshot_bytes(
            generation_seq,
            timestamp_unix_ms,
            payload,
            label_zh,
        )?;
        self.push_history(format!(
            "写入热备份槽位 #{}（代际 {}，{} 字节）",
            meta.slot_index, meta.generation_seq, meta.payload_bytes
        ));
        Ok(meta)
    }

    pub fn append_wal_tx(
        &mut self,
        lsn: u64,
        delta_payload: &[u8],
    ) -> Result<u32, HotBackupVaultBridgeError> {
        let frame_crc = self.vault.append_wal_tx(lsn, delta_payload)?;
        Ok(frame_crc)
    }

    pub fn set_slot_pinned(
        &mut self,
        slot_index: u16,
        pinned: bool,
    ) -> Result<(), HotBackupVaultBridgeError> {
        self.vault.set_slot_pinned(slot_index, pinned)?;
        if pinned {
            self.pinned_slots.insert(slot_index);
            self.push_history(format!("已置顶保护热备份槽位 #{slot_index}"));
        } else {
            self.pinned_slots.remove(&slot_index);
            self.push_history(format!("已取消置顶热备份槽位 #{slot_index}"));
        }
        Ok(())
    }

    #[must_use]
    pub fn is_slot_pinned(&self, slot_index: u16) -> bool {
        self.pinned_slots.contains(&slot_index)
    }

    pub fn mark_clean_shutdown(&mut self) {
        self.vault.mark_clean_shutdown();
        self.push_history("会话已正常退出，热备份状态标记为安全".to_owned());
    }

    #[must_use]
    pub fn inspect_recovery_plan(&self) -> CrashRecoveryPlan {
        self.vault.inspect_and_plan_recovery()
    }

    #[must_use]
    pub fn build_timeline_viewmodel(&self) -> HotBackupTimelineVm {
        let plan = self.vault.inspect_and_plan_recovery();
        let mut intact_count = 0_usize;
        let mut tail_recovered_count = 0_usize;
        let mut corrupted_count = 0_usize;

        let mut sorted_slots = plan.slots;
        sorted_slots.sort_by(|a, b| {
            b.generation_seq
                .cmp(&a.generation_seq)
                .then_with(|| a.slot_index.cmp(&b.slot_index))
        });

        let mut entries = Vec::with_capacity(sorted_slots.len().min(MAX_RING_PREVIEW_SLOTS));
        for meta in sorted_slots {
            match meta.integrity {
                BackupSlotIntegrity::VerifiedIntact => intact_count += 1,
                BackupSlotIntegrity::TailTruncatedRecovered => tail_recovered_count += 1,
                BackupSlotIntegrity::CorruptedRejected => corrupted_count += 1,
            }
            if entries.len() < MAX_RING_PREVIEW_SLOTS {
                let is_latest_healthy = plan.latest_healthy_slot == Some(meta.slot_index);
                let is_selected = self.selected_slot == Some(meta.slot_index);
                let is_selectable = meta.integrity != BackupSlotIntegrity::CorruptedRejected;
                let is_pinned = self.pinned_slots.contains(&meta.slot_index);
                let delta_tx_count = meta.tx_lsn_end.saturating_sub(meta.tx_lsn_start);
                entries.push(HotBackupSlotEntryVm {
                    slot_index: meta.slot_index,
                    generation_seq: meta.generation_seq,
                    timestamp_unix_ms: meta.timestamp_unix_ms,
                    tx_lsn_start: meta.tx_lsn_start,
                    tx_lsn_end: meta.tx_lsn_end,
                    delta_tx_count,
                    payload_bytes: meta.payload_bytes,
                    payload_crc32c: meta.payload_crc32c,
                    payload_fnv64: meta.payload_fnv64,
                    integrity: meta.integrity,
                    integrity_label_zh: slot_integrity_label_zh(meta.integrity).to_owned(),
                    is_latest_healthy,
                    is_selected,
                    is_selectable,
                    is_pinned,
                    label_zh: meta.label_zh,
                });
            }
        }

        let used_bytes = self.vault.total_used_bytes();
        let max_total_bytes = self.vault.max_total_bytes();
        let usage_percent = if max_total_bytes == 0 {
            0
        } else {
            let pct = used_bytes.saturating_mul(100) / max_total_bytes;
            u8::try_from(pct.min(100)).unwrap_or(100)
        };

        let total_slots = intact_count
            .saturating_add(tail_recovered_count)
            .saturating_add(corrupted_count);

        let shutdown_banner_zh = if !plan.unclean_shutdown_detected {
            format!(
                "上次会话正常退出，环形保险库当前保存 {total_slots}/{} 个槽位",
                self.vault.max_slots()
            )
        } else if plan.latest_healthy_slot.is_none() {
            "检测到上次异常退出，当前暂无可用的健康热备份槽位".to_owned()
        } else if plan.discarded_corrupt_tail_bytes > 0 {
            format!(
                "检测到异常退出并已自动隔离 {} 字节损坏尾帧，可安全重放 {} 笔增量事务",
                plan.discarded_corrupt_tail_bytes, plan.recovered_tx_count
            )
        } else {
            format!(
                "检测到异常退出，已锁定最新健康热备份槽位，可无损重放 {} 笔增量事务",
                plan.recovered_tx_count
            )
        };

        HotBackupTimelineVm {
            shutdown_banner_zh,
            unclean_shutdown_detected: plan.unclean_shutdown_detected,
            total_slots,
            capacity_slots: self.vault.max_slots(),
            intact_count,
            tail_recovered_count,
            corrupted_count,
            latest_healthy_slot: plan.latest_healthy_slot,
            used_bytes,
            max_total_bytes,
            usage_percent,
            discarded_corrupt_tail_bytes: plan.discarded_corrupt_tail_bytes,
            recovered_tx_count: plan.recovered_tx_count,
            entries,
        }
    }

    pub fn verify_slot_integrity_gate(
        &self,
        slot_index: u16,
        expected_crc32c: Option<u32>,
        expected_fnv64: Option<u64>,
    ) -> Result<IntegrityGateReport, HotBackupVaultBridgeError> {
        let plan = self.vault.inspect_and_plan_recovery();
        let Some(meta) = plan.slots.iter().find(|s| s.slot_index == slot_index) else {
            return Ok(IntegrityGateReport {
                slot_index,
                generation_seq: 0,
                expected_crc32c,
                actual_crc32c: None,
                expected_fnv64,
                actual_fnv64: None,
                passed: false,
                outcome: IntegrityGateOutcome::RejectedSlotMissing,
                message_zh: format!("未找到热备份槽位 #{slot_index}，已拒绝进入恢复流程"),
            });
        };

        if meta.integrity == BackupSlotIntegrity::CorruptedRejected {
            return Ok(IntegrityGateReport {
                slot_index,
                generation_seq: meta.generation_seq,
                expected_crc32c,
                actual_crc32c: Some(meta.payload_crc32c),
                expected_fnv64,
                actual_fnv64: Some(meta.payload_fnv64),
                passed: false,
                outcome: IntegrityGateOutcome::RejectedCorrupted,
                message_zh: format!("槽位 #{slot_index} 内容校验损坏并已被隔离，禁止恢复"),
            });
        }

        if let Some(exp_crc) = expected_crc32c
            && meta.payload_crc32c != exp_crc
        {
            return Ok(IntegrityGateReport {
                slot_index,
                generation_seq: meta.generation_seq,
                expected_crc32c,
                actual_crc32c: Some(meta.payload_crc32c),
                expected_fnv64,
                actual_fnv64: Some(meta.payload_fnv64),
                passed: false,
                outcome: IntegrityGateOutcome::RejectedHashMismatch,
                message_zh: format!(
                    "槽位 #{slot_index} 的 CRC32C 哈希不匹配（期望 {exp_crc:#010x}，实际 {:#010x}）",
                    meta.payload_crc32c
                ),
            });
        }

        if let Some(exp_fnv) = expected_fnv64
            && meta.payload_fnv64 != exp_fnv
        {
            return Ok(IntegrityGateReport {
                slot_index,
                generation_seq: meta.generation_seq,
                expected_crc32c,
                actual_crc32c: Some(meta.payload_crc32c),
                expected_fnv64,
                actual_fnv64: Some(meta.payload_fnv64),
                passed: false,
                outcome: IntegrityGateOutcome::RejectedHashMismatch,
                message_zh: format!(
                    "槽位 #{slot_index} 的 FNV64 哈希不匹配（期望 {exp_fnv:#018x}，实际 {:#018x}）",
                    meta.payload_fnv64
                ),
            });
        }

        let outcome = if meta.integrity == BackupSlotIntegrity::TailTruncatedRecovered {
            IntegrityGateOutcome::TailRepaired
        } else {
            IntegrityGateOutcome::Verified
        };
        let message_zh = match outcome {
            IntegrityGateOutcome::Verified => {
                format!(
                    "槽位 #{slot_index}（代际 {}）双哈希完整性校验通过",
                    meta.generation_seq
                )
            }
            IntegrityGateOutcome::TailRepaired => {
                format!(
                    "槽位 #{slot_index}（代际 {}）已自动截断损坏尾帧并通过完整性校验",
                    meta.generation_seq
                )
            }
            IntegrityGateOutcome::RejectedCorrupted
            | IntegrityGateOutcome::RejectedHashMismatch
            | IntegrityGateOutcome::RejectedSlotMissing => String::new(),
        };

        Ok(IntegrityGateReport {
            slot_index,
            generation_seq: meta.generation_seq,
            expected_crc32c,
            actual_crc32c: Some(meta.payload_crc32c),
            expected_fnv64,
            actual_fnv64: Some(meta.payload_fnv64),
            passed: true,
            outcome,
            message_zh,
        })
    }

    pub fn preview_diff_against_baseline(
        &self,
        target_slot_index: u16,
        baseline_slot_index: Option<u16>,
    ) -> Result<TimePointDiffPreviewVm, HotBackupVaultBridgeError> {
        let plan = self.vault.inspect_and_plan_recovery();
        let target = plan
            .slots
            .iter()
            .find(|s| s.slot_index == target_slot_index)
            .ok_or(HotBackupVaultBridgeError::SlotNotFound {
                slot_index: target_slot_index,
            })?;
        if target.integrity == BackupSlotIntegrity::CorruptedRejected {
            return Err(HotBackupVaultBridgeError::SlotCorrupted {
                slot_index: target_slot_index,
            });
        }

        let baseline = match baseline_slot_index {
            Some(idx) => Some(
                plan.slots
                    .iter()
                    .find(|s| s.slot_index == idx)
                    .ok_or(HotBackupVaultBridgeError::SlotNotFound { slot_index: idx })?,
            ),
            None => None,
        };

        let (
            direction,
            lsn_delta,
            payload_bytes_delta,
            timestamp_delta_ms,
            crc32c_changed,
            fnv64_changed,
            baseline_generation_seq,
        ) = match baseline {
            Some(base) => {
                let dir = if target.generation_seq > base.generation_seq {
                    TimePointDiffDirection::ForwardFromBaseline
                } else if target.generation_seq < base.generation_seq {
                    TimePointDiffDirection::BackwardToOlder
                } else {
                    TimePointDiffDirection::SamePoint
                };
                let lsn_diff = i128::from(target.tx_lsn_end) - i128::from(base.tx_lsn_end);
                let target_bytes = i64::try_from(target.payload_bytes).unwrap_or(i64::MAX);
                let base_bytes = i64::try_from(base.payload_bytes).unwrap_or(i64::MAX);
                let bytes_diff = target_bytes.saturating_sub(base_bytes);
                let target_ts = i64::try_from(target.timestamp_unix_ms).unwrap_or(i64::MAX);
                let base_ts = i64::try_from(base.timestamp_unix_ms).unwrap_or(i64::MAX);
                let ts_diff = target_ts.saturating_sub(base_ts);
                let crc_diff = target.payload_crc32c != base.payload_crc32c;
                let fnv_diff = target.payload_fnv64 != base.payload_fnv64;
                (
                    dir,
                    lsn_diff,
                    bytes_diff,
                    ts_diff,
                    crc_diff,
                    fnv_diff,
                    Some(base.generation_seq),
                )
            }
            None => (
                TimePointDiffDirection::NoBaseline,
                0,
                0,
                0,
                false,
                false,
                None,
            ),
        };

        let replayed_tx_count_from_target = if plan.latest_healthy_slot == Some(target_slot_index) {
            plan.recovered_tx_count
        } else {
            0
        };
        let requires_confirmation =
            !matches!(direction, TimePointDiffDirection::SamePoint) || baseline.is_none();

        let summary_zh = match direction {
            TimePointDiffDirection::ForwardFromBaseline => format!(
                "目标槽位 #{}（代际 {}）比基准更新：事务差值 {:+}，载荷变化 {:+} 字节，可重放 {} 笔尾事务",
                target.slot_index,
                target.generation_seq,
                lsn_delta,
                payload_bytes_delta,
                replayed_tx_count_from_target
            ),
            TimePointDiffDirection::BackwardToOlder => format!(
                "目标槽位 #{}（代际 {}）将回退至更早时间点：事务差值 {:+}，载荷变化 {:+} 字节，请二次确认",
                target.slot_index, target.generation_seq, lsn_delta, payload_bytes_delta
            ),
            TimePointDiffDirection::SamePoint => format!(
                "目标槽位 #{}（代际 {}）与基准时间点完全一致",
                target.slot_index, target.generation_seq
            ),
            TimePointDiffDirection::NoBaseline => format!(
                "独立预览目标槽位 #{}（代际 {}），载荷 {} 字节，可重放 {} 笔增量事务",
                target.slot_index,
                target.generation_seq,
                target.payload_bytes,
                replayed_tx_count_from_target
            ),
        };

        Ok(TimePointDiffPreviewVm {
            target_slot_index: target.slot_index,
            target_generation_seq: target.generation_seq,
            baseline_slot_index,
            baseline_generation_seq,
            direction,
            direction_label_zh: direction.label_zh().to_owned(),
            lsn_delta,
            payload_bytes_delta,
            timestamp_delta_ms,
            replayed_tx_count_from_target,
            discarded_corrupt_tail_bytes: plan.discarded_corrupt_tail_bytes,
            crc32c_changed,
            fnv64_changed,
            requires_confirmation,
            summary_zh,
        })
    }

    pub fn detect_crash_and_enter_wizard(&mut self) -> RollbackWizardPhase {
        let plan = self.vault.inspect_and_plan_recovery();
        if !plan.unclean_shutdown_detected {
            self.phase = RollbackWizardPhase::Idle;
            self.push_history("启动自检通过：未检测到异常退出".to_owned());
            return self.phase.clone();
        }
        self.selected_slot = plan.latest_healthy_slot;
        self.phase = RollbackWizardPhase::CrashDetected {
            latest_healthy_slot: plan.latest_healthy_slot,
            recovered_tx_count: plan.recovered_tx_count,
        };
        match plan.latest_healthy_slot {
            Some(slot) => self.push_history(format!(
                "检测到异常退出，自动推荐健康槽位 #{slot}（可重放 {} 笔事务）",
                plan.recovered_tx_count
            )),
            None => self.push_history("检测到异常退出，但未找到可用的健康槽位".to_owned()),
        }
        self.phase.clone()
    }

    pub fn select_slot(
        &mut self,
        slot_index: u16,
    ) -> Result<RollbackWizardPhase, HotBackupVaultBridgeError> {
        let gate = self.verify_slot_integrity_gate(slot_index, None, None)?;
        if !gate.passed {
            return match gate.outcome {
                IntegrityGateOutcome::RejectedSlotMissing => {
                    Err(HotBackupVaultBridgeError::SlotNotFound { slot_index })
                }
                _ => Err(HotBackupVaultBridgeError::SlotCorrupted { slot_index }),
            };
        }
        self.selected_slot = Some(slot_index);
        self.last_diff_preview = None;
        self.phase = RollbackWizardPhase::SlotSelected {
            target_slot_index: slot_index,
        };
        self.push_history(format!("向导已选择热备份槽位 #{slot_index}"));
        Ok(self.phase.clone())
    }

    pub fn preview_selected_diff(
        &mut self,
        baseline_slot_index: Option<u16>,
    ) -> Result<TimePointDiffPreviewVm, HotBackupVaultBridgeError> {
        let target_slot_index = self
            .selected_slot
            .ok_or(HotBackupVaultBridgeError::NoSlotSelected)?;
        let preview = self.preview_diff_against_baseline(target_slot_index, baseline_slot_index)?;
        self.last_diff_preview = Some(preview.clone());
        self.phase = RollbackWizardPhase::DiffPreviewed {
            target_slot_index,
            baseline_slot_index,
        };
        self.push_history(format!(
            "已完成槽位 #{target_slot_index} 的时间点差异预览（{}）",
            preview.direction_label_zh
        ));
        Ok(preview)
    }

    pub fn request_rollback_confirmation(
        &mut self,
        disposition: VaultRestoreDisposition,
    ) -> Result<RollbackWizardPhase, HotBackupVaultBridgeError> {
        let target_slot_index = match self.phase {
            RollbackWizardPhase::SlotSelected { target_slot_index }
            | RollbackWizardPhase::DiffPreviewed {
                target_slot_index, ..
            } => target_slot_index,
            RollbackWizardPhase::CrashDetected {
                latest_healthy_slot: Some(slot_idx),
                ..
            } => slot_idx,
            _ => {
                return Err(HotBackupVaultBridgeError::InvalidWizardTransition {
                    current_phase_zh: self.phase.label_zh().to_owned(),
                    action_zh: "发起回滚二次确认".to_owned(),
                });
            }
        };
        self.selected_slot = Some(target_slot_index);
        self.phase = RollbackWizardPhase::AwaitingConfirmation {
            target_slot_index,
            disposition,
        };
        self.push_history(format!(
            "槽位 #{target_slot_index} 已进入二次确认（方式：{}）",
            disposition.label_zh()
        ));
        Ok(self.phase.clone())
    }

    pub fn confirm_and_execute_rollback(
        &mut self,
    ) -> Result<(Option<RestoredPayloadBundle>, RollbackReceipt), HotBackupVaultBridgeError> {
        let (target_slot_index, disposition) = match self.phase {
            RollbackWizardPhase::AwaitingConfirmation {
                target_slot_index,
                disposition,
            } => (target_slot_index, disposition),
            _ => {
                return Err(HotBackupVaultBridgeError::ConfirmationRequired);
            }
        };

        if disposition == VaultRestoreDisposition::KeepCurrentProject {
            let receipt = RollbackReceipt {
                target_slot_index,
                generation_seq: 0,
                final_lsn: 0,
                replayed_tx_count: 0,
                combined_crc32c: 0,
                combined_fnv64: 0,
                discarded_corrupt_tail_bytes: 0,
                disposition,
                preserve_original_file: true,
                message_zh: "已选择保留当前原工程，未执行热备份覆盖".to_owned(),
            };
            self.last_receipt = Some(receipt.clone());
            self.phase = RollbackWizardPhase::Cancelled {
                reason_zh: "用户选择保留当前原工程".to_owned(),
            };
            self.push_history("用户保留当前原工程，安全退出恢复向导".to_owned());
            return Ok((None, receipt));
        }

        let gate = self.verify_slot_integrity_gate(target_slot_index, None, None)?;
        if !gate.passed {
            self.phase = RollbackWizardPhase::Failed {
                reason_zh: gate.message_zh.clone(),
            };
            self.push_history(format!("完整性门禁阻断恢复：{}", gate.message_zh));
            return Err(HotBackupVaultBridgeError::SlotCorrupted {
                slot_index: target_slot_index,
            });
        }

        let bundle = match self.vault.execute_atomic_restore(target_slot_index) {
            Ok(val) => val,
            Err(err) => {
                let reason_zh = format!("执行原子回滚失败：{err}");
                self.phase = RollbackWizardPhase::Failed {
                    reason_zh: reason_zh.clone(),
                };
                self.push_history(reason_zh);
                return Err(HotBackupVaultBridgeError::Vault(err));
            }
        };

        let message_zh = match disposition {
            VaultRestoreDisposition::RollbackActiveSession => format!(
                "已一键回滚至热备份槽位 #{}（代际 {}），重放 {} 笔增量事务，最终 LSN {}",
                bundle.slot_meta.slot_index,
                bundle.slot_meta.generation_seq,
                bundle.replayed_tx_count,
                bundle.final_lsn
            ),
            VaultRestoreDisposition::SaveAsRecoveryCopy => format!(
                "已从热备份槽位 #{}（代际 {}）另存恢复工程副本，重放 {} 笔事务，原文件已完整保留",
                bundle.slot_meta.slot_index,
                bundle.slot_meta.generation_seq,
                bundle.replayed_tx_count
            ),
            VaultRestoreDisposition::KeepCurrentProject => String::new(),
        };

        let receipt = RollbackReceipt {
            target_slot_index: bundle.slot_meta.slot_index,
            generation_seq: bundle.slot_meta.generation_seq,
            final_lsn: bundle.final_lsn,
            replayed_tx_count: bundle.replayed_tx_count,
            combined_crc32c: bundle.combined_crc32c,
            combined_fnv64: bundle.combined_fnv64,
            discarded_corrupt_tail_bytes: bundle.discarded_corrupt_tail_bytes,
            disposition,
            preserve_original_file: true,
            message_zh: message_zh.clone(),
        };
        self.last_receipt = Some(receipt.clone());
        self.phase = RollbackWizardPhase::Completed {
            target_slot_index: bundle.slot_meta.slot_index,
            final_lsn: bundle.final_lsn,
            replayed_tx_count: bundle.replayed_tx_count,
            message_zh: message_zh.clone(),
        };
        self.push_history(message_zh);
        Ok((Some(bundle), receipt))
    }

    pub fn one_click_crash_rollback(
        &mut self,
    ) -> Result<(RestoredPayloadBundle, RollbackReceipt), HotBackupVaultBridgeError> {
        let plan = self.vault.inspect_and_plan_recovery();
        let target_slot_index = plan.latest_healthy_slot.ok_or_else(|| {
            let reason = "未找到可用的健康热备份槽位，无法执行一键回滚".to_owned();
            self.phase = RollbackWizardPhase::Failed {
                reason_zh: reason.clone(),
            };
            self.push_history(reason);
            HotBackupVaultBridgeError::NoHealthySlotAvailable
        })?;
        self.selected_slot = Some(target_slot_index);
        self.phase = RollbackWizardPhase::AwaitingConfirmation {
            target_slot_index,
            disposition: VaultRestoreDisposition::RollbackActiveSession,
        };
        let (maybe_bundle, receipt) = self.confirm_and_execute_rollback()?;
        let bundle = maybe_bundle.ok_or(HotBackupVaultBridgeError::NoHealthySlotAvailable)?;
        Ok((bundle, receipt))
    }

    pub fn cancel_wizard(&mut self, reason_zh: &str) -> RollbackWizardPhase {
        let reason = if reason_zh.trim().is_empty() {
            "用户已取消热备份恢复向导".to_owned()
        } else {
            reason_zh.to_owned()
        };
        self.phase = RollbackWizardPhase::Cancelled {
            reason_zh: reason.clone(),
        };
        self.push_history(format!("已取消恢复向导：{reason}"));
        self.phase.clone()
    }

    pub fn reset_wizard(&mut self) {
        self.selected_slot = None;
        self.last_diff_preview = None;
        self.phase = RollbackWizardPhase::Idle;
        self.push_history("已重置热备份恢复向导状态机".to_owned());
    }

    fn push_history(&mut self, entry: String) {
        if self.transition_history.len() >= MAX_WIZARD_AUDIT_ENTRIES {
            self.transition_history.remove(0);
        }
        self.transition_history.push(entry);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_bridge() -> HotBackupVaultBridge {
        match HotBackupVaultBridge::with_defaults() {
            Ok(bridge) => bridge,
            Err(err) => panic!("初始化热备份桥接失败：{err}"),
        }
    }

    #[test]
    fn clean_shutdown_stays_idle_and_reports_clean_banner() {
        let mut bridge = new_bridge();
        let phase = bridge.detect_crash_and_enter_wizard();
        assert_eq!(phase, RollbackWizardPhase::Idle);
        let vm = bridge.build_timeline_viewmodel();
        assert!(!vm.unclean_shutdown_detected);
        assert_eq!(vm.total_slots, 0);
        assert_eq!(vm.capacity_slots, DEFAULT_RING_SLOT_COUNT);
        assert_eq!(vm.latest_healthy_slot, None);
        assert!(vm.shutdown_banner_zh.contains("正常退出"));
    }

    #[test]
    fn unclean_shutdown_enters_crash_detected_and_sorts_timeline_newest_first() {
        let mut bridge = new_bridge();
        assert!(
            bridge
                .record_snapshot(1, 1000, b"snap-a", "自动备份 1")
                .is_ok()
        );
        assert!(bridge.append_wal_tx(1, b"tx-1").is_ok());
        assert!(
            bridge
                .record_snapshot(2, 2000, b"snap-b", "自动备份 2")
                .is_ok()
        );
        assert!(bridge.append_wal_tx(2, b"tx-2").is_ok());
        assert!(bridge.append_wal_tx(3, b"tx-3").is_ok());

        let phase = bridge.detect_crash_and_enter_wizard();
        assert!(matches!(
            phase,
            RollbackWizardPhase::CrashDetected {
                latest_healthy_slot: Some(_),
                recovered_tx_count: 2
            }
        ));

        let vm = bridge.build_timeline_viewmodel();
        assert!(vm.unclean_shutdown_detected);
        assert_eq!(vm.total_slots, 2);
        assert_eq!(vm.intact_count, 2);
        assert_eq!(vm.corrupted_count, 0);
        assert_eq!(vm.entries[0].generation_seq, 2);
        assert_eq!(vm.entries[1].generation_seq, 1);
        assert!(vm.entries[0].is_latest_healthy);
        assert!(vm.entries[0].is_selected);
        assert_eq!(vm.entries[0].integrity_label_zh, "完整可恢复");
        assert!(vm.shutdown_banner_zh.contains("异常退出"));
    }

    #[test]
    fn ring_buffer_wraparound_respects_slot_capacity_and_budget() {
        let mut bridge = match HotBackupVaultBridge::new(4, 16 * 1024) {
            Ok(b) => b,
            Err(err) => panic!("初始化小容量桥接失败：{err}"),
        };
        for seq in 1..=10_u64 {
            let payload = format!("project-state-{seq}");
            assert!(
                bridge
                    .record_snapshot(seq, seq * 1000, payload.as_bytes(), "环形快照")
                    .is_ok()
            );
        }
        let vm = bridge.build_timeline_viewmodel();
        assert_eq!(vm.total_slots, 4);
        assert_eq!(vm.capacity_slots, 4);
        assert!(vm.used_bytes <= vm.max_total_bytes);
        assert_eq!(vm.entries[0].generation_seq, 10);
        assert_eq!(vm.entries[3].generation_seq, 7);
    }

    #[test]
    fn pinning_slot_marks_entry_and_updates_audit_history() {
        let mut bridge = new_bridge();
        let meta = match bridge.record_snapshot(1, 1000, b"pinned-data", "重要节点") {
            Ok(val) => val,
            Err(err) => panic!("写入快照失败：{err}"),
        };
        assert!(!bridge.is_slot_pinned(meta.slot_index));
        assert!(bridge.set_slot_pinned(meta.slot_index, true).is_ok());
        assert!(bridge.is_slot_pinned(meta.slot_index));

        let vm = bridge.build_timeline_viewmodel();
        assert!(vm.entries[0].is_pinned);

        assert!(bridge.set_slot_pinned(meta.slot_index, false).is_ok());
        assert!(!bridge.is_slot_pinned(meta.slot_index));
    }

    #[test]
    fn integrity_hash_gate_passes_matching_and_rejects_mismatched_hashes() {
        let mut bridge = new_bridge();
        let payload = b"verified-project-payload";
        let (expected_crc, expected_fnv) = compute_payload_digests(payload);
        let meta = match bridge.record_snapshot(1, 1000, payload, "校验基线") {
            Ok(val) => val,
            Err(err) => panic!("写入快照失败：{err}"),
        };

        let pass = match bridge.verify_slot_integrity_gate(
            meta.slot_index,
            Some(expected_crc),
            Some(expected_fnv),
        ) {
            Ok(val) => val,
            Err(err) => panic!("校验门禁执行失败：{err}"),
        };
        assert!(pass.passed);
        assert_eq!(pass.outcome, IntegrityGateOutcome::Verified);
        assert!(pass.message_zh.contains("双哈希完整性校验通过"));

        let bad_crc = match bridge.verify_slot_integrity_gate(
            meta.slot_index,
            Some(expected_crc ^ 0xFFFF_FFFF),
            Some(expected_fnv),
        ) {
            Ok(val) => val,
            Err(err) => panic!("CRC 不匹配校验执行失败：{err}"),
        };
        assert!(!bad_crc.passed);
        assert_eq!(bad_crc.outcome, IntegrityGateOutcome::RejectedHashMismatch);
        assert!(bad_crc.message_zh.contains("CRC32C"));

        let bad_fnv = match bridge.verify_slot_integrity_gate(
            meta.slot_index,
            Some(expected_crc),
            Some(expected_fnv ^ 0x1),
        ) {
            Ok(val) => val,
            Err(err) => panic!("FNV 不匹配校验执行失败：{err}"),
        };
        assert!(!bad_fnv.passed);
        assert_eq!(bad_fnv.outcome, IntegrityGateOutcome::RejectedHashMismatch);
        assert!(bad_fnv.message_zh.contains("FNV64"));

        let missing = match bridge.verify_slot_integrity_gate(99, None, None) {
            Ok(val) => val,
            Err(err) => panic!("缺失槽位校验执行失败：{err}"),
        };
        assert!(!missing.passed);
        assert_eq!(missing.outcome, IntegrityGateOutcome::RejectedSlotMissing);
    }

    #[test]
    fn tail_truncated_wal_stream_triggers_tail_repaired_gate_and_banner() {
        let mut bridge = new_bridge();
        let meta = match bridge.record_snapshot(1, 1000, b"base-snap", "尾帧测试") {
            Ok(val) => val,
            Err(err) => panic!("写入快照失败：{err}"),
        };
        assert!(bridge.append_wal_tx(1, b"delta-1").is_ok());
        let mut raw = bridge.vault().export_wal_stream();
        raw.extend_from_slice(&[0xDE, 0xAD, 0xBE, 0xEF, 0x42, 0x99]);
        let scan = bridge.vault_mut().ingest_raw_wal_stream(&raw);
        assert_eq!(scan.discarded_tail_bytes, 6);

        let gate = match bridge.verify_slot_integrity_gate(meta.slot_index, None, None) {
            Ok(val) => val,
            Err(err) => panic!("尾帧修复门禁检查失败：{err}"),
        };
        assert!(gate.passed);
        assert_eq!(gate.outcome, IntegrityGateOutcome::TailRepaired);
        assert_eq!(gate.outcome.label_zh(), "尾帧修复后通过");

        let vm = bridge.build_timeline_viewmodel();
        assert_eq!(vm.tail_recovered_count, 1);
        assert_eq!(vm.discarded_corrupt_tail_bytes, 6);
        assert!(vm.shutdown_banner_zh.contains("6 字节"));
    }

    #[test]
    fn diff_time_point_preview_computes_all_directions() {
        let mut bridge = new_bridge();
        let s1 = match bridge.record_snapshot(1, 1000, b"small", "早期快照") {
            Ok(val) => val,
            Err(err) => panic!("写入快照 1 失败：{err}"),
        };
        assert!(bridge.append_wal_tx(1, b"t1").is_ok());
        assert!(bridge.append_wal_tx(2, b"t2").is_ok());
        let s2 = match bridge.record_snapshot(2, 5000, b"much-larger-state", "最新快照") {
            Ok(val) => val,
            Err(err) => panic!("写入快照 2 失败：{err}"),
        };

        let forward = match bridge.preview_diff_against_baseline(s2.slot_index, Some(s1.slot_index))
        {
            Ok(val) => val,
            Err(err) => panic!("前向差异预览失败：{err}"),
        };
        assert_eq!(
            forward.direction,
            TimePointDiffDirection::ForwardFromBaseline
        );
        assert_eq!(forward.lsn_delta, 2);
        assert!(forward.payload_bytes_delta > 0);
        assert_eq!(forward.timestamp_delta_ms, 4000);
        assert!(forward.crc32c_changed);
        assert!(forward.fnv64_changed);

        let backward =
            match bridge.preview_diff_against_baseline(s1.slot_index, Some(s2.slot_index)) {
                Ok(val) => val,
                Err(err) => panic!("回退差异预览失败：{err}"),
            };
        assert_eq!(backward.direction, TimePointDiffDirection::BackwardToOlder);
        assert_eq!(backward.lsn_delta, -2);
        assert!(backward.payload_bytes_delta < 0);
        assert!(backward.summary_zh.contains("回退"));

        let same = match bridge.preview_diff_against_baseline(s2.slot_index, Some(s2.slot_index)) {
            Ok(val) => val,
            Err(err) => panic!("同点差异预览失败：{err}"),
        };
        assert_eq!(same.direction, TimePointDiffDirection::SamePoint);
        assert!(!same.requires_confirmation);

        let standalone = match bridge.preview_diff_against_baseline(s2.slot_index, None) {
            Ok(val) => val,
            Err(err) => panic!("独立预览失败：{err}"),
        };
        assert_eq!(standalone.direction, TimePointDiffDirection::NoBaseline);
        assert!(standalone.requires_confirmation);
    }

    #[test]
    fn wizard_state_machine_happy_path_executes_atomic_rollback() {
        let mut bridge = new_bridge();
        let s1 = match bridge.record_snapshot(1, 1000, b"v1-base", "快照 1") {
            Ok(val) => val,
            Err(err) => panic!("写入快照 1 失败：{err}"),
        };
        let s2 = match bridge.record_snapshot(2, 2000, b"v2-latest", "快照 2") {
            Ok(val) => val,
            Err(err) => panic!("写入快照 2 失败：{err}"),
        };
        assert!(bridge.append_wal_tx(10, b"edit-1").is_ok());
        assert!(bridge.append_wal_tx(11, b"edit-2").is_ok());

        let detected = bridge.detect_crash_and_enter_wizard();
        assert!(matches!(
            detected,
            RollbackWizardPhase::CrashDetected { .. }
        ));

        let selected = match bridge.select_slot(s2.slot_index) {
            Ok(val) => val,
            Err(err) => panic!("选择槽位失败：{err}"),
        };
        assert_eq!(
            selected,
            RollbackWizardPhase::SlotSelected {
                target_slot_index: s2.slot_index
            }
        );

        let preview = match bridge.preview_selected_diff(Some(s1.slot_index)) {
            Ok(val) => val,
            Err(err) => panic!("预览差异失败：{err}"),
        };
        assert_eq!(
            preview.direction,
            TimePointDiffDirection::ForwardFromBaseline
        );
        assert!(bridge.last_diff_preview().is_some());

        let awaiting = match bridge
            .request_rollback_confirmation(VaultRestoreDisposition::RollbackActiveSession)
        {
            Ok(val) => val,
            Err(err) => panic!("发起确认失败：{err}"),
        };
        assert!(matches!(
            awaiting,
            RollbackWizardPhase::AwaitingConfirmation { .. }
        ));

        let (maybe_bundle, receipt) = match bridge.confirm_and_execute_rollback() {
            Ok(val) => val,
            Err(err) => panic!("执行回滚失败：{err}"),
        };
        let bundle = match maybe_bundle {
            Some(val) => val,
            None => panic!("应返回已恢复的数据包"),
        };
        assert_eq!(bundle.base_payload, b"v2-latest");
        assert_eq!(receipt.replayed_tx_count, 2);
        assert_eq!(receipt.final_lsn, 11);
        assert!(receipt.preserve_original_file);
        assert!(
            verify_restored_bundle_hashes(&bundle, receipt.combined_crc32c, receipt.combined_fnv64)
                .is_ok()
        );
        assert!(matches!(
            bridge.phase(),
            RollbackWizardPhase::Completed {
                replayed_tx_count: 2,
                ..
            }
        ));
    }

    #[test]
    fn one_click_crash_rollback_restores_latest_healthy_slot() {
        let mut bridge = new_bridge();
        assert!(
            bridge
                .record_snapshot(1, 1000, b"crash-base", "崩溃前快照")
                .is_ok()
        );
        assert!(bridge.append_wal_tx(5, b"wal-5").is_ok());
        assert!(bridge.append_wal_tx(6, b"wal-6").is_ok());

        let (bundle, receipt) = match bridge.one_click_crash_rollback() {
            Ok(val) => val,
            Err(err) => panic!("一键回滚失败：{err}"),
        };
        assert_eq!(bundle.base_payload, b"crash-base");
        assert_eq!(receipt.replayed_tx_count, 2);
        assert_eq!(receipt.final_lsn, 6);
        assert!(receipt.message_zh.contains("已一键回滚"));
        assert_eq!(bridge.last_receipt(), Some(&receipt));
    }

    #[test]
    fn save_as_copy_and_keep_current_project_dispositions_work() {
        let mut bridge = new_bridge();
        let meta = match bridge.record_snapshot(1, 1000, b"copy-payload", "副本测试") {
            Ok(val) => val,
            Err(err) => panic!("写入快照失败：{err}"),
        };
        assert!(bridge.select_slot(meta.slot_index).is_ok());
        assert!(
            bridge
                .request_rollback_confirmation(VaultRestoreDisposition::SaveAsRecoveryCopy)
                .is_ok()
        );
        let (bundle, receipt) = match bridge.confirm_and_execute_rollback() {
            Ok(val) => val,
            Err(err) => panic!("另存副本失败：{err}"),
        };
        assert!(bundle.is_some());
        assert_eq!(
            receipt.disposition,
            VaultRestoreDisposition::SaveAsRecoveryCopy
        );
        assert!(receipt.message_zh.contains("另存恢复工程副本"));

        assert!(bridge.select_slot(meta.slot_index).is_ok());
        assert!(
            bridge
                .request_rollback_confirmation(VaultRestoreDisposition::KeepCurrentProject)
                .is_ok()
        );
        let (no_bundle, keep_receipt) = match bridge.confirm_and_execute_rollback() {
            Ok(val) => val,
            Err(err) => panic!("保留原工程失败：{err}"),
        };
        assert!(no_bundle.is_none());
        assert_eq!(
            keep_receipt.disposition,
            VaultRestoreDisposition::KeepCurrentProject
        );
        assert!(matches!(
            bridge.phase(),
            RollbackWizardPhase::Cancelled { .. }
        ));
    }

    #[test]
    fn invalid_transitions_and_unconfirmed_execution_fail_explicitly() {
        let mut bridge = new_bridge();
        assert_eq!(
            bridge.confirm_and_execute_rollback(),
            Err(HotBackupVaultBridgeError::ConfirmationRequired)
        );
        assert!(matches!(
            bridge.preview_selected_diff(None),
            Err(HotBackupVaultBridgeError::NoSlotSelected)
        ));
        assert!(matches!(
            bridge.request_rollback_confirmation(VaultRestoreDisposition::RollbackActiveSession),
            Err(HotBackupVaultBridgeError::InvalidWizardTransition { .. })
        ));
        assert_eq!(
            bridge.one_click_crash_rollback(),
            Err(HotBackupVaultBridgeError::NoHealthySlotAvailable)
        );
    }

    #[test]
    fn cancel_reset_and_bounded_transition_history() {
        let mut bridge = new_bridge();
        for seq in 1..=(MAX_WIZARD_AUDIT_ENTRIES + 10) {
            let payload = format!("history-state-{seq}");
            assert!(
                bridge
                    .record_snapshot(seq as u64, seq as u64 * 10, payload.as_bytes(), "历史记录")
                    .is_ok()
            );
        }
        assert_eq!(bridge.transition_history().len(), MAX_WIZARD_AUDIT_ENTRIES);

        let cancelled = bridge.cancel_wizard("");
        assert!(matches!(cancelled, RollbackWizardPhase::Cancelled { .. }));
        bridge.reset_wizard();
        assert_eq!(bridge.phase(), &RollbackWizardPhase::Idle);
        assert_eq!(bridge.selected_slot(), None);
        assert!(bridge.last_diff_preview().is_none());
    }

    #[test]
    fn json_round_trip_for_viewmodels_and_reports() {
        let mut bridge = new_bridge();
        let meta = match bridge.record_snapshot(1, 1000, b"json-payload", "序列化验证") {
            Ok(val) => val,
            Err(err) => panic!("写入快照失败：{err}"),
        };
        let vm = bridge.build_timeline_viewmodel();
        let vm_json = match serde_json::to_string(&vm) {
            Ok(val) => val,
            Err(err) => panic!("时间线序列化失败：{err}"),
        };
        let vm_back: HotBackupTimelineVm = match serde_json::from_str(&vm_json) {
            Ok(val) => val,
            Err(err) => panic!("时间线反序列化失败：{err}"),
        };
        assert_eq!(vm_back, vm);

        let gate = match bridge.verify_slot_integrity_gate(meta.slot_index, None, None) {
            Ok(val) => val,
            Err(err) => panic!("门禁报告生成失败：{err}"),
        };
        let gate_json = match serde_json::to_string(&gate) {
            Ok(val) => val,
            Err(err) => panic!("门禁报告序列化失败：{err}"),
        };
        let gate_back: IntegrityGateReport = match serde_json::from_str(&gate_json) {
            Ok(val) => val,
            Err(err) => panic!("门禁报告反序列化失败：{err}"),
        };
        assert_eq!(gate_back, gate);

        let preview = match bridge.preview_diff_against_baseline(meta.slot_index, None) {
            Ok(val) => val,
            Err(err) => panic!("差异预览生成失败：{err}"),
        };
        let preview_json = match serde_json::to_string(&preview) {
            Ok(val) => val,
            Err(err) => panic!("差异预览序列化失败：{err}"),
        };
        let preview_back: TimePointDiffPreviewVm = match serde_json::from_str(&preview_json) {
            Ok(val) => val,
            Err(err) => panic!("差异预览反序列化失败：{err}"),
        };
        assert_eq!(preview_back, preview);
    }

    #[test]
    fn restored_bundle_hash_guard_rejects_tampered_digest() {
        let mut bridge = new_bridge();
        assert!(
            bridge
                .record_snapshot(1, 1000, b"guard-payload", "哈希守护")
                .is_ok()
        );
        let (bundle, receipt) = match bridge.one_click_crash_rollback() {
            Ok(val) => val,
            Err(err) => panic!("回滚失败：{err}"),
        };
        assert!(
            verify_restored_bundle_hashes(&bundle, receipt.combined_crc32c, receipt.combined_fnv64)
                .is_ok()
        );
        assert_eq!(
            verify_restored_bundle_hashes(
                &bundle,
                receipt.combined_crc32c ^ 1,
                receipt.combined_fnv64
            ),
            Err(HotBackupVaultBridgeError::RestoredBundleHashMismatch)
        );
    }
}
