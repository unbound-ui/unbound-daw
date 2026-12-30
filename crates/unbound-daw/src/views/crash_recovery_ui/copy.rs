pub const COPY_WORKSPACE_TITLE: &str = "工程可靠性与崩溃恢复中心";
pub const COPY_WORKSPACE_SUBTITLE: &str = "启动异常恢复向导、工程内存预算监控与分轨流式导出管理";

pub const COPY_ACC_WORKSPACE_ROOT: &str = "工程可靠性与崩溃恢复监控工作区";
pub const COPY_ACC_DIALOG_CANVAS: &str = "崩溃启动恢复向导视图";
pub const COPY_ACC_MEMORY_CANVAS: &str = "工程内存预算监控画布";
pub const COPY_ACC_EXPORT_CANVAS: &str = "流式分轨导出监控画布";

pub const COPY_DIALOG_TITLE: &str = "检测到未正常关闭的工程进度";
pub const COPY_DIALOG_SUBTITLE: &str = "已为您扫描到可恢复的未保存创作记录，请选择后续处理方式";
pub const COPY_DIALOG_SCANNING: &str = "正在扫描上次会话的增量保护记录，请稍候";
pub const COPY_DIALOG_HIDDEN: &str = "当前无需恢复，工程保护状态正常";
pub const COPY_DIALOG_APPLYING: &str = "正在执行所选恢复操作，请勿强制退出";
pub const COPY_DIALOG_COMPLETED: &str = "恢复流程已完成，可安全继续创作";
pub const COPY_DIALOG_FAILED: &str = "本次恢复操作未能完成，原始保护记录已完整保留";

pub const COPY_ACTION_RESTORE_LATEST: &str = "一键恢复最新未保存进度";
pub const COPY_ACTION_SAVE_AS_COPY: &str = "另存为新工程副本";
pub const COPY_ACTION_INSPECT_DIAGNOSTICS: &str = "查看损坏帧诊断";
pub const COPY_ACTION_IGNORE_AND_CLEAN: &str = "忽略并清理草稿";
pub const COPY_ACTION_CONFIRM_DISCARD: &str = "确认清理未保存草稿";
pub const COPY_ACTION_CANCEL_DISCARD: &str = "返回保留保护记录";
pub const COPY_ACTION_RETRY_RECOVERY: &str = "返回选择恢复方案";
pub const COPY_ACTION_SAFE_SKIP: &str = "暂不恢复并进入主界面";
pub const COPY_ACTION_CLOSE_DIALOG: &str = "完成并关闭向导";
pub const COPY_ACTION_HIDE_DIAGNOSTICS: &str = "收起损坏帧诊断";

pub const COPY_DISCARD_WARNING_TITLE: &str = "二次确认：即将清理未保存草稿";
pub const COPY_DISCARD_WARNING_BODY: &str =
    "清理后将无法通过本次向导找回未保存的编辑步骤，建议先另存为新工程副本";

pub const COPY_INTEGRITY_INTACT: &str = "完整无损";
pub const COPY_INTEGRITY_TAIL_REPAIRED: &str = "尾帧已自动自愈";
pub const COPY_INTEGRITY_PARTIAL_CORRUPT: &str = "部分记录受损";
pub const COPY_INTEGRITY_UNREADABLE: &str = "记录无法解析";

pub const COPY_TAIL_HEALED_YES: &str = "已触发尾帧自愈并保留前置健康记录";
pub const COPY_TAIL_HEALED_NO: &str = "未发生尾帧截断";

pub const COPY_DIAG_SECTION_TITLE: &str = "损坏帧诊断明细";
pub const COPY_DIAG_EMPTY: &str = "所有增量保护记录校验正常，未发现损坏帧";
pub const COPY_DIAG_REASON_TRUNCATED_TAIL: &str = "尾部写入未完成导致帧截断";
pub const COPY_DIAG_REASON_CHECKSUM_MISMATCH: &str = "校验摘要不一致，已隔离异常帧";
pub const COPY_DIAG_REASON_SEQUENCE_GAP: &str = "记录序号不连续，已截断至最后一致点";
pub const COPY_DIAG_REASON_HEADER_DAMAGED: &str = "帧头结构受损，已跳过异常区段";

pub const COPY_ERR_IO_READ: &str = "读取本地工程保护记录时遇到磁盘访问异常，已保留原始记录";
pub const COPY_ERR_COPY_TARGET_DENIED: &str =
    "另存为新工程副本时目标位置不可写入，请更换保存位置后重试";
pub const COPY_ERR_INTEGRITY_BLOCKED: &str =
    "选中记录受损较重，建议先查看损坏帧诊断或另存为新工程副本";
pub const COPY_ERR_CLEANUP_FAILED: &str = "清理临时草稿未完全成功，原始工程文件未受影响";

pub const COPY_MEMORY_HUD_TITLE: &str = "工程内存预算监控台";
pub const COPY_MEMORY_TOTAL_LABEL: &str = "当前工程总内存";
pub const COPY_MEMORY_UNDO_LABEL: &str = "撤销历史占比";
pub const COPY_MEMORY_CACHE_LABEL: &str = "波形与音频缓存占比";
pub const COPY_MEMORY_OTHER_LABEL: &str = "其他工程数据占比";
pub const COPY_MEMORY_ACTION_COMPACT: &str = "一键压缩历史并释放缓存";
pub const COPY_MEMORY_ALERT_HIGH: &str = "内存负载偏高，建议立即压缩历史并释放缓存以保持流畅";
pub const COPY_MEMORY_ALERT_CRITICAL: &str = "内存已逼近临界上限，请立即执行一键压缩历史并释放缓存";
pub const COPY_MEMORY_STATUS_HEALTHY: &str = "内存预算充裕，当前运行状态平稳";
pub const COPY_MEMORY_STATUS_ELEVATED: &str = "内存占用略有上升，持续监测中";

pub const COPY_PRESSURE_NORMAL: &str = "正常";
pub const COPY_PRESSURE_ELEVATED: &str = "偏高";
pub const COPY_PRESSURE_HIGH: &str = "高负载";
pub const COPY_PRESSURE_CRITICAL: &str = "临界";

pub const COPY_EXPORT_MONITOR_TITLE: &str = "流式分轨导出监控面板";
pub const COPY_EXPORT_PREFLIGHT_PENDING: &str = "磁盘空间预检等待中";
pub const COPY_EXPORT_PREFLIGHT_PASSED: &str = "磁盘空间预检通过";
pub const COPY_EXPORT_PREFLIGHT_INSUFFICIENT: &str = "目标磁盘剩余空间不足，已提前拦截导出";
pub const COPY_EXPORT_ACTION_SAFE_CANCEL: &str = "安全取消导出";
pub const COPY_EXPORT_ACTION_RESUME: &str = "断点续导剩余分轨";

pub const COPY_STAGE_IDLE: &str = "等待开始";
pub const COPY_STAGE_PREFLIGHT: &str = "磁盘空间预检";
pub const COPY_STAGE_LOUDNESS_SCAN: &str = "响度与尾音扫描";
pub const COPY_STAGE_STREAM_RENDERING: &str = "分块流式渲染写出";
pub const COPY_STAGE_FINALIZING: &str = "封装校验与落盘";
pub const COPY_STAGE_CANCELLING: &str = "正在安全取消并清理半成品";
pub const COPY_STAGE_CANCELLED: &str = "已安全取消，已完成分轨已记入断点";
pub const COPY_STAGE_BLOCKED_DISK: &str = "磁盘空间不足，已安全中止";
pub const COPY_STAGE_COMPLETED: &str = "全部分轨流式导出已完成";
pub const COPY_STAGE_FAILED: &str = "导出过程中发生异常，已保留已完成分轨";

pub const COPY_STEM_STATUS_PENDING: &str = "等待中";
pub const COPY_STEM_STATUS_RENDERING: &str = "渲染中";
pub const COPY_STEM_STATUS_COMPLETED: &str = "已完成";
pub const COPY_STEM_STATUS_CANCELLED: &str = "已取消";
pub const COPY_STEM_STATUS_SKIPPED_CHECKPOINT: &str = "断点复用";

pub const COPY_REPORT_LOUDNESS_PASS: &str = "响度与真峰值门禁全部达标";
pub const COPY_REPORT_LOUDNESS_WARN: &str = "部分分轨接近响度上限，请复核监听";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_WORKSPACE_TITLE,
    COPY_WORKSPACE_SUBTITLE,
    COPY_ACC_WORKSPACE_ROOT,
    COPY_ACC_DIALOG_CANVAS,
    COPY_ACC_MEMORY_CANVAS,
    COPY_ACC_EXPORT_CANVAS,
    COPY_DIALOG_TITLE,
    COPY_DIALOG_SUBTITLE,
    COPY_DIALOG_SCANNING,
    COPY_DIALOG_HIDDEN,
    COPY_DIALOG_APPLYING,
    COPY_DIALOG_COMPLETED,
    COPY_DIALOG_FAILED,
    COPY_ACTION_RESTORE_LATEST,
    COPY_ACTION_SAVE_AS_COPY,
    COPY_ACTION_INSPECT_DIAGNOSTICS,
    COPY_ACTION_IGNORE_AND_CLEAN,
    COPY_ACTION_CONFIRM_DISCARD,
    COPY_ACTION_CANCEL_DISCARD,
    COPY_ACTION_RETRY_RECOVERY,
    COPY_ACTION_SAFE_SKIP,
    COPY_ACTION_CLOSE_DIALOG,
    COPY_ACTION_HIDE_DIAGNOSTICS,
    COPY_DISCARD_WARNING_TITLE,
    COPY_DISCARD_WARNING_BODY,
    COPY_INTEGRITY_INTACT,
    COPY_INTEGRITY_TAIL_REPAIRED,
    COPY_INTEGRITY_PARTIAL_CORRUPT,
    COPY_INTEGRITY_UNREADABLE,
    COPY_TAIL_HEALED_YES,
    COPY_TAIL_HEALED_NO,
    COPY_DIAG_SECTION_TITLE,
    COPY_DIAG_EMPTY,
    COPY_DIAG_REASON_TRUNCATED_TAIL,
    COPY_DIAG_REASON_CHECKSUM_MISMATCH,
    COPY_DIAG_REASON_SEQUENCE_GAP,
    COPY_DIAG_REASON_HEADER_DAMAGED,
    COPY_ERR_IO_READ,
    COPY_ERR_COPY_TARGET_DENIED,
    COPY_ERR_INTEGRITY_BLOCKED,
    COPY_ERR_CLEANUP_FAILED,
    COPY_MEMORY_HUD_TITLE,
    COPY_MEMORY_TOTAL_LABEL,
    COPY_MEMORY_UNDO_LABEL,
    COPY_MEMORY_CACHE_LABEL,
    COPY_MEMORY_OTHER_LABEL,
    COPY_MEMORY_ACTION_COMPACT,
    COPY_MEMORY_ALERT_HIGH,
    COPY_MEMORY_ALERT_CRITICAL,
    COPY_MEMORY_STATUS_HEALTHY,
    COPY_MEMORY_STATUS_ELEVATED,
    COPY_PRESSURE_NORMAL,
    COPY_PRESSURE_ELEVATED,
    COPY_PRESSURE_HIGH,
    COPY_PRESSURE_CRITICAL,
    COPY_EXPORT_MONITOR_TITLE,
    COPY_EXPORT_PREFLIGHT_PENDING,
    COPY_EXPORT_PREFLIGHT_PASSED,
    COPY_EXPORT_PREFLIGHT_INSUFFICIENT,
    COPY_EXPORT_ACTION_SAFE_CANCEL,
    COPY_EXPORT_ACTION_RESUME,
    COPY_STAGE_IDLE,
    COPY_STAGE_PREFLIGHT,
    COPY_STAGE_LOUDNESS_SCAN,
    COPY_STAGE_STREAM_RENDERING,
    COPY_STAGE_FINALIZING,
    COPY_STAGE_CANCELLING,
    COPY_STAGE_CANCELLED,
    COPY_STAGE_BLOCKED_DISK,
    COPY_STAGE_COMPLETED,
    COPY_STAGE_FAILED,
    COPY_STEM_STATUS_PENDING,
    COPY_STEM_STATUS_RENDERING,
    COPY_STEM_STATUS_COMPLETED,
    COPY_STEM_STATUS_CANCELLED,
    COPY_STEM_STATUS_SKIPPED_CHECKPOINT,
    COPY_REPORT_LOUDNESS_PASS,
    COPY_REPORT_LOUDNESS_WARN,
];

#[must_use]
pub fn format_bytes_zh(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let value = bytes as f64;
    if value >= GIB {
        format!("{:.2} 吉字节", value / GIB)
    } else if value >= MIB {
        format!("{:.1} 兆字节", value / MIB)
    } else if value >= KIB {
        format!("{:.1} 千字节", value / KIB)
    } else {
        format!("{bytes} 字节")
    }
}

#[must_use]
pub fn format_duration_zh(seconds: f32) -> String {
    let clamped = if seconds.is_finite() {
        seconds.max(0.0).round() as u64
    } else {
        0
    };
    let mins = clamped / 60;
    let secs = clamped % 60;
    if mins > 0 {
        format!("{mins} 分 {secs:02} 秒")
    } else {
        format!("{secs} 秒")
    }
}

#[must_use]
pub fn format_version_delta_zh(saved_ver: u64, recoverable_ver: u64, tx_count: u64) -> String {
    format!("上次保存第 {saved_ver} 版 → 可恢复第 {recoverable_ver} 版（新增 {tx_count} 笔编辑）")
}

#[must_use]
pub fn format_crash_time_zh(timestamp_label: &str) -> String {
    format!("异常中断时间：{timestamp_label}")
}

#[must_use]
pub fn format_discard_summary_zh(project_name: &str, tx_count: u64) -> String {
    format!("工程「{project_name}」有 {tx_count} 笔未保存编辑将在清理后丢失")
}

#[must_use]
pub fn format_memory_ratio_zh(label: &str, bytes: u64, percent: f32) -> String {
    format!("{label}：{}（{:.1}%）", format_bytes_zh(bytes), percent)
}

#[must_use]
pub fn format_release_result_zh(reclaimed_bytes: u64, compacted_steps: usize) -> String {
    format!(
        "已回收 {}，压缩历史 {} 步",
        format_bytes_zh(reclaimed_bytes),
        compacted_steps
    )
}

#[must_use]
pub fn format_disk_preflight_passed_zh(required_bytes: u64, available_bytes: u64) -> String {
    format!(
        "预计需要 {}，当前可用 {}",
        format_bytes_zh(required_bytes),
        format_bytes_zh(available_bytes)
    )
}

#[must_use]
pub fn format_disk_preflight_deficit_zh(
    required_bytes: u64,
    available_bytes: u64,
    deficit_bytes: u64,
) -> String {
    format!(
        "需要 {}，仅余 {}，尚缺 {}",
        format_bytes_zh(required_bytes),
        format_bytes_zh(available_bytes),
        format_bytes_zh(deficit_bytes)
    )
}

#[must_use]
pub fn format_export_eta_zh(elapsed_secs: f32, remaining_secs: Option<f32>) -> String {
    match remaining_secs {
        Some(rem) => format!(
            "已用 {} · 预计剩余 {}",
            format_duration_zh(elapsed_secs),
            format_duration_zh(rem)
        ),
        None => format!("已用 {} · 剩余时间估算中", format_duration_zh(elapsed_secs)),
    }
}

#[must_use]
pub fn format_completion_report_zh(
    completed_stems: usize,
    total_bytes: u64,
    elapsed_secs: f32,
) -> String {
    format!(
        "已完成 {completed_stems} 条分轨，共写入 {}，总耗时 {}",
        format_bytes_zh(total_bytes),
        format_duration_zh(elapsed_secs)
    )
}
