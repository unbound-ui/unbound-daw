pub const COPY_PANEL_TITLE: &str = "批量渲染队列";
pub const COPY_PANEL_SUBTITLE: &str = "多任务离线导出进度与异常恢复控制台";
pub const COPY_ACC_PANEL_ROOT: &str = "批量渲染队列面板";
pub const COPY_ACC_PANEL_CANVAS: &str = "批量渲染队列画布";

pub const COPY_SUMMARY_TOTAL_LABEL: &str = "队列总数";
pub const COPY_SUMMARY_QUEUED_LABEL: &str = "排队中";
pub const COPY_SUMMARY_RUNNING_LABEL: &str = "渲染中";
pub const COPY_SUMMARY_COMPLETED_LABEL: &str = "已完成";
pub const COPY_SUMMARY_FAILED_LABEL: &str = "已失败";
pub const COPY_SUMMARY_CANCELLED_LABEL: &str = "已取消";
pub const COPY_PROGRESS_HEADER: &str = "总渲染进度";

pub const COPY_COL_TASK: &str = "任务名称";
pub const COPY_COL_FORMAT: &str = "输出规格";
pub const COPY_COL_STATUS: &str = "当前状态";
pub const COPY_COL_PROGRESS: &str = "渲染进度";
pub const COPY_COL_ACTION: &str = "操作";

pub const COPY_STATUS_QUEUED: &str = "排队中";
pub const COPY_STATUS_RUNNING: &str = "渲染中";
pub const COPY_STATUS_COMPLETED: &str = "已完成";
pub const COPY_STATUS_FAILED: &str = "失败";
pub const COPY_STATUS_CANCELLED: &str = "已取消";

pub const COPY_BTN_RETRY: &str = "重试";
pub const COPY_BTN_CANCEL: &str = "取消";
pub const COPY_BTN_RETRY_ALL_FAILED: &str = "重试全部失败项";
pub const COPY_BTN_CANCEL_ACTIVE: &str = "取消活动任务";
pub const COPY_BTN_CLEAR_DONE: &str = "清理已完成";

pub const COPY_EMPTY_QUEUE: &str = "当前渲染队列为空，请先添加导出任务";
pub const COPY_ERROR_DISK_FULL: &str = "目标磁盘空间不足";
pub const COPY_ERROR_CLIPPING: &str = "检测到峰值过载";
pub const COPY_ERROR_CANCELLED: &str = "已由用户手动取消";

pub const COPY_DEFAULT_TASK_MASTER: &str = "立体声母带终混";
pub const COPY_DEFAULT_TASK_VOCAL: &str = "人声分轨导出";
pub const COPY_DEFAULT_TASK_DRUMS: &str = "鼓组分轨导出";
pub const COPY_DEFAULT_TASK_BASS: &str = "贝斯分轨导出";
pub const COPY_DEFAULT_TASK_INST: &str = "纯伴奏版本";

pub const COPY_FORMAT_MASTER_SPEC: &str = "四十八千赫兹 二十四位 立体声";
pub const COPY_FORMAT_STEM_SPEC: &str = "四十八千赫兹 三十二位浮点 立体声";
pub const COPY_FORMAT_COMPACT_SPEC: &str = "四十四点一千赫兹 十六位 立体声";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_ACC_PANEL_ROOT,
    COPY_ACC_PANEL_CANVAS,
    COPY_SUMMARY_TOTAL_LABEL,
    COPY_SUMMARY_QUEUED_LABEL,
    COPY_SUMMARY_RUNNING_LABEL,
    COPY_SUMMARY_COMPLETED_LABEL,
    COPY_SUMMARY_FAILED_LABEL,
    COPY_SUMMARY_CANCELLED_LABEL,
    COPY_PROGRESS_HEADER,
    COPY_COL_TASK,
    COPY_COL_FORMAT,
    COPY_COL_STATUS,
    COPY_COL_PROGRESS,
    COPY_COL_ACTION,
    COPY_STATUS_QUEUED,
    COPY_STATUS_RUNNING,
    COPY_STATUS_COMPLETED,
    COPY_STATUS_FAILED,
    COPY_STATUS_CANCELLED,
    COPY_BTN_RETRY,
    COPY_BTN_CANCEL,
    COPY_BTN_RETRY_ALL_FAILED,
    COPY_BTN_CANCEL_ACTIVE,
    COPY_BTN_CLEAR_DONE,
    COPY_EMPTY_QUEUE,
    COPY_ERROR_DISK_FULL,
    COPY_ERROR_CLIPPING,
    COPY_ERROR_CANCELLED,
    COPY_DEFAULT_TASK_MASTER,
    COPY_DEFAULT_TASK_VOCAL,
    COPY_DEFAULT_TASK_DRUMS,
    COPY_DEFAULT_TASK_BASS,
    COPY_DEFAULT_TASK_INST,
    COPY_FORMAT_MASTER_SPEC,
    COPY_FORMAT_STEM_SPEC,
    COPY_FORMAT_COMPACT_SPEC,
];

#[must_use]
pub fn format_progress_percent(progress: f32) -> String {
    let clamped = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let percent = (clamped * 100.0).round() as u32;
    format!("{percent}%")
}

#[must_use]
pub fn format_count_label(label: &str, count: usize) -> String {
    format!("{label} {count}")
}

#[must_use]
pub fn format_eta_text(eta_seconds: u32) -> String {
    let minutes = eta_seconds / 60;
    let seconds = eta_seconds % 60;
    if minutes > 0 {
        format!("预计剩余 {minutes}分{seconds:02}秒")
    } else {
        format!("预计剩余 {seconds}秒")
    }
}
