use crate::views::hot_backup_recovery_ui::state::{
    HotBackupSlotIntegrity, PendingRecoveryOperation, RecoveryWizardPhase,
};

pub const COPY_WIZARD_TITLE: &str = "异常崩溃热备份恢复向导";
pub const COPY_WIZARD_SUBTITLE: &str = "环形热备份时间线 · 差异预览 · 一键原子恢复";
pub const COPY_ACC_ROOT: &str = "异常崩溃热备份时间线与一键原子恢复向导面板";
pub const COPY_ACC_CANVAS: &str = "崩溃警示横幅、热备份时间线列表、差异摘要与原子恢复操作画布";

pub const COPY_BANNER_CRASH_TITLE: &str = "检测到上次工程异常退出，已自动准备热备份恢复方案";
pub const COPY_BANNER_HEALTHY_TITLE: &str = "工程上次正常退出，可按需浏览历史热备份时间线";
pub const COPY_BANNER_TAIL_TRUNCATED: &str = "已自动截断并隔离损坏尾帧，最新健康进度可无损恢复";
pub const COPY_BANNER_TAIL_INTACT: &str = "全部热备份校验通过，未发现尾部写入中断";

pub const COPY_TIMELINE_TITLE: &str = "热备份时间线（最多 16 个环形槽位）";
pub const COPY_TIMELINE_FILTER_ALL: &str = "显示全部槽位";
pub const COPY_TIMELINE_FILTER_RESTORABLE: &str = "仅看可恢复槽位";
pub const COPY_TIMELINE_EMPTY: &str = "当前筛选条件下没有可用的热备份槽位";

pub const COPY_BADGE_INTACT: &str = "完整可恢复";
pub const COPY_BADGE_TAIL_RECOVERED: &str = "已自动修复尾帧";
pub const COPY_BADGE_CORRUPTED: &str = "已隔离损坏槽";

pub const COPY_DIFF_TITLE: &str = "选中备份差异摘要";
pub const COPY_DIFF_EMPTY: &str = "请在左侧时间线选择一个热备份槽位查看变更详情";
pub const COPY_DIFF_PROTECTED_NOTICE: &str = "原始工程文件受保护，执行恢复前将自动保留原档副本";
pub const COPY_DIFF_CORRUPTED_NOTICE: &str =
    "该备份槽位校验未通过，已被安全隔离，禁止直接恢复，请选择其他健康槽位";
pub const COPY_DIFF_METRIC_ADDED_TRACKS: &str = "新增音轨数量";
pub const COPY_DIFF_METRIC_MODIFIED_TRACKS: &str = "变更音轨数量";
pub const COPY_DIFF_METRIC_ADDED_CLIPS: &str = "新增编曲片段";
pub const COPY_DIFF_METRIC_RESCUED_OPS: &str = "抢救未保存操作步数";
pub const COPY_DIFF_METRIC_AUTOMATION: &str = "自动化控制点变动";
pub const COPY_DIFF_METRIC_ETA: &str = "预计原子恢复耗时";

pub const COPY_BTN_RESTORE_SELECTED: &str = "一键恢复选中备份";
pub const COPY_BTN_SAVE_NEW_COPY: &str = "另存为新工程副本";
pub const COPY_BTN_KEEP_ORIGINAL: &str = "保留当前原文件";
pub const COPY_BTN_CONFIRM_EXEC: &str = "确认执行";
pub const COPY_BTN_CANCEL_BACK: &str = "返回上一步";

pub const COPY_MODAL_TITLE_RESTORE: &str = "二次确认：一键原子恢复选中备份";
pub const COPY_MODAL_DESC_RESTORE: &str =
    "将把当前工作区原子切换至选中热备份状态，原工程文件会先自动留档保护。";
pub const COPY_MODAL_TITLE_SAVE_COPY: &str = "二次确认：另存为新工程副本";
pub const COPY_MODAL_DESC_SAVE_COPY: &str =
    "将基于选中热备份生成独立的新工程副本文件，不改动当前原工程。";
pub const COPY_MODAL_TITLE_DISCARD: &str = "二次确认：保留原文件并丢弃未保存草稿";
pub const COPY_MODAL_DESC_DISCARD: &str =
    "将放弃本次崩溃抢救的临时草稿变更，直接打开上次手动保存的原始工程文件。";

pub const COPY_PHASE_SELECTING: &str = "选择备份槽位";
pub const COPY_PHASE_PREVIEWING: &str = "差异预览就绪";
pub const COPY_PHASE_CONFIRMING: &str = "等待二次确认";
pub const COPY_PHASE_RESTORING: &str = "正在执行原子恢复";
pub const COPY_PHASE_COMPLETED: &str = "恢复流程已完成";
pub const COPY_PHASE_CANCELLED: &str = "已取消恢复向导";

pub const COPY_STATUS_READY: &str = "已定位最新健康热备份，可核对右侧差异摘要后一键恢复";
pub const COPY_STATUS_SLOT_SELECTED: &str = "已切换目标备份槽位，右侧已刷新差异预览";
pub const COPY_STATUS_CORRUPTED_BLOCKED: &str =
    "当前选中的槽位已损坏隔离，请选择完整或已修复的槽位";
pub const COPY_STATUS_CONFIRM_RESTORE: &str = "请确认是否一键原子恢复当前选中的热备份槽位";
pub const COPY_STATUS_CONFIRM_SAVE_COPY: &str = "请确认是否将选中热备份另存为独立新工程副本";
pub const COPY_STATUS_CONFIRM_DISCARD: &str = "丢弃抢救草稿前请二次确认，避免误失未保存进度";
pub const COPY_STATUS_CONFIRM_CANCELLED: &str = "已取消二次确认，返回备份差异预览";
pub const COPY_STATUS_RESTORING: &str = "正在执行原子恢复与完整性校验，请稍候";
pub const COPY_STATUS_RESTORED_OK: &str = "已一键原子恢复至选中热备份，工程状态完整可用";
pub const COPY_STATUS_SAVED_COPY_OK: &str = "已成功另存为新工程副本，原工程文件保持不变";
pub const COPY_STATUS_KEPT_ORIGINAL_OK: &str = "已保留上次手动保存的原工程文件并清理临时草稿";
pub const COPY_STATUS_RESTORE_FAILED: &str =
    "恢复执行未完成，原工程未受影响，请改选其他健康槽位重试";
pub const COPY_STATUS_WIZARD_CANCELLED: &str = "已关闭热备份恢复向导，热备份槽位仍保留在保险库中";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WIZARD_TITLE,
    COPY_WIZARD_SUBTITLE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    COPY_BANNER_CRASH_TITLE,
    COPY_BANNER_HEALTHY_TITLE,
    COPY_BANNER_TAIL_TRUNCATED,
    COPY_BANNER_TAIL_INTACT,
    COPY_TIMELINE_TITLE,
    COPY_TIMELINE_FILTER_ALL,
    COPY_TIMELINE_FILTER_RESTORABLE,
    COPY_TIMELINE_EMPTY,
    COPY_BADGE_INTACT,
    COPY_BADGE_TAIL_RECOVERED,
    COPY_BADGE_CORRUPTED,
    COPY_DIFF_TITLE,
    COPY_DIFF_EMPTY,
    COPY_DIFF_PROTECTED_NOTICE,
    COPY_DIFF_CORRUPTED_NOTICE,
    COPY_DIFF_METRIC_ADDED_TRACKS,
    COPY_DIFF_METRIC_MODIFIED_TRACKS,
    COPY_DIFF_METRIC_ADDED_CLIPS,
    COPY_DIFF_METRIC_RESCUED_OPS,
    COPY_DIFF_METRIC_AUTOMATION,
    COPY_DIFF_METRIC_ETA,
    COPY_BTN_RESTORE_SELECTED,
    COPY_BTN_SAVE_NEW_COPY,
    COPY_BTN_KEEP_ORIGINAL,
    COPY_BTN_CONFIRM_EXEC,
    COPY_BTN_CANCEL_BACK,
    COPY_MODAL_TITLE_RESTORE,
    COPY_MODAL_DESC_RESTORE,
    COPY_MODAL_TITLE_SAVE_COPY,
    COPY_MODAL_DESC_SAVE_COPY,
    COPY_MODAL_TITLE_DISCARD,
    COPY_MODAL_DESC_DISCARD,
    COPY_PHASE_SELECTING,
    COPY_PHASE_PREVIEWING,
    COPY_PHASE_CONFIRMING,
    COPY_PHASE_RESTORING,
    COPY_PHASE_COMPLETED,
    COPY_PHASE_CANCELLED,
    COPY_STATUS_READY,
    COPY_STATUS_SLOT_SELECTED,
    COPY_STATUS_CORRUPTED_BLOCKED,
    COPY_STATUS_CONFIRM_RESTORE,
    COPY_STATUS_CONFIRM_SAVE_COPY,
    COPY_STATUS_CONFIRM_DISCARD,
    COPY_STATUS_CONFIRM_CANCELLED,
    COPY_STATUS_RESTORING,
    COPY_STATUS_RESTORED_OK,
    COPY_STATUS_SAVED_COPY_OK,
    COPY_STATUS_KEPT_ORIGINAL_OK,
    COPY_STATUS_RESTORE_FAILED,
    COPY_STATUS_WIZARD_CANCELLED,
];

#[must_use]
pub const fn integrity_badge_copy(integrity: HotBackupSlotIntegrity) -> &'static str {
    match integrity {
        HotBackupSlotIntegrity::VerifiedIntact => COPY_BADGE_INTACT,
        HotBackupSlotIntegrity::TailTruncatedRecovered => COPY_BADGE_TAIL_RECOVERED,
        HotBackupSlotIntegrity::CorruptedRejected => COPY_BADGE_CORRUPTED,
    }
}

#[must_use]
pub const fn phase_badge_copy(phase: RecoveryWizardPhase) -> &'static str {
    match phase {
        RecoveryWizardPhase::SelectingSlot => COPY_PHASE_SELECTING,
        RecoveryWizardPhase::PreviewingDiff => COPY_PHASE_PREVIEWING,
        RecoveryWizardPhase::ConfirmingAction(_) => COPY_PHASE_CONFIRMING,
        RecoveryWizardPhase::Restoring => COPY_PHASE_RESTORING,
        RecoveryWizardPhase::Completed(_) => COPY_PHASE_COMPLETED,
        RecoveryWizardPhase::Cancelled => COPY_PHASE_CANCELLED,
    }
}

#[must_use]
pub const fn modal_copy_for_operation(
    op: PendingRecoveryOperation,
) -> (&'static str, &'static str) {
    match op {
        PendingRecoveryOperation::AtomicRestoreSelected { .. } => {
            (COPY_MODAL_TITLE_RESTORE, COPY_MODAL_DESC_RESTORE)
        }
        PendingRecoveryOperation::SaveAsNewCopy { .. } => {
            (COPY_MODAL_TITLE_SAVE_COPY, COPY_MODAL_DESC_SAVE_COPY)
        }
        PendingRecoveryOperation::KeepOriginalAndDiscardDraft => {
            (COPY_MODAL_TITLE_DISCARD, COPY_MODAL_DESC_DISCARD)
        }
    }
}

#[must_use]
pub fn format_payload_size_zh(bytes: u64) -> String {
    if bytes >= 1024 * 1024 {
        let mib = (bytes as f64) / (1024.0 * 1024.0);
        format!("{mib:.1} 兆字节")
    } else if bytes >= 1024 {
        let kib = bytes / 1024;
        format!("{kib} 千字节")
    } else {
        format!("{bytes} 字节")
    }
}

#[must_use]
pub fn format_restore_eta_zh(ms: u32) -> String {
    if ms < 1000 {
        format!("约 {ms} 毫秒")
    } else {
        let sec = f64::from(ms) / 1000.0;
        format!("约 {sec:.2} 秒")
    }
}
