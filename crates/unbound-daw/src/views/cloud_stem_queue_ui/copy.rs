#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CloudStemQueueCopyCatalog {
    pub title: &'static str,
    pub subtitle: &'static str,
    pub tab_all: &'static str,
    pub tab_uploading: &'static str,
    pub tab_downloading: &'static str,
    pub tab_retrying: &'static str,
    pub tab_verified: &'static str,
    pub tab_failed: &'static str,
    pub col_stem: &'static str,
    pub col_direction: &'static str,
    pub col_progress: &'static str,
    pub col_status: &'static str,
    pub col_retries: &'static str,
    pub action_pause: &'static str,
    pub action_resume: &'static str,
    pub action_retry: &'static str,
    pub action_cancel: &'static str,
    pub badge_peak_alert: &'static str,
    pub empty_state: &'static str,
    pub direction_upload: &'static str,
    pub direction_download: &'static str,
    pub priority_critical: &'static str,
    pub priority_high: &'static str,
    pub priority_normal: &'static str,
    pub priority_background: &'static str,
    pub status_pending: &'static str,
    pub status_uploading: &'static str,
    pub status_downloading: &'static str,
    pub status_paused: &'static str,
    pub status_retrying: &'static str,
    pub status_verifying: &'static str,
    pub status_verified: &'static str,
    pub status_failed: &'static str,
    pub status_cancelled: &'static str,
}

pub const UI_COPY_CATALOG: CloudStemQueueCopyCatalog = CloudStemQueueCopyCatalog {
    title: "云端干声传输队列",
    subtitle: "断点续传分片调度、校验状态与真峰值预检",
    tab_all: "全部任务",
    tab_uploading: "上传中",
    tab_downloading: "下载中",
    tab_retrying: "重试中",
    tab_verified: "已校验",
    tab_failed: "失败",
    col_stem: "干声轨道",
    col_direction: "方向与优先级",
    col_progress: "分片进度",
    col_status: "状态",
    col_retries: "重试次数",
    action_pause: "暂停",
    action_resume: "继续",
    action_retry: "重试",
    action_cancel: "取消",
    badge_peak_alert: "峰值告警",
    empty_state: "当前筛选条件下暂无传输任务",
    direction_upload: "上传",
    direction_download: "下载",
    priority_critical: "紧急",
    priority_high: "高",
    priority_normal: "普通",
    priority_background: "后台",
    status_pending: "排队中",
    status_uploading: "上传中",
    status_downloading: "下载中",
    status_paused: "已暂停",
    status_retrying: "重试中",
    status_verifying: "校验中",
    status_verified: "已校验",
    status_failed: "失败",
    status_cancelled: "已取消",
};

pub fn all_copy_entries() -> [&'static str; 34] {
    [
        UI_COPY_CATALOG.title,
        UI_COPY_CATALOG.subtitle,
        UI_COPY_CATALOG.tab_all,
        UI_COPY_CATALOG.tab_uploading,
        UI_COPY_CATALOG.tab_downloading,
        UI_COPY_CATALOG.tab_retrying,
        UI_COPY_CATALOG.tab_verified,
        UI_COPY_CATALOG.tab_failed,
        UI_COPY_CATALOG.col_stem,
        UI_COPY_CATALOG.col_direction,
        UI_COPY_CATALOG.col_progress,
        UI_COPY_CATALOG.col_status,
        UI_COPY_CATALOG.col_retries,
        UI_COPY_CATALOG.action_pause,
        UI_COPY_CATALOG.action_resume,
        UI_COPY_CATALOG.action_retry,
        UI_COPY_CATALOG.action_cancel,
        UI_COPY_CATALOG.badge_peak_alert,
        UI_COPY_CATALOG.empty_state,
        UI_COPY_CATALOG.direction_upload,
        UI_COPY_CATALOG.direction_download,
        UI_COPY_CATALOG.priority_critical,
        UI_COPY_CATALOG.priority_high,
        UI_COPY_CATALOG.priority_normal,
        UI_COPY_CATALOG.priority_background,
        UI_COPY_CATALOG.status_pending,
        UI_COPY_CATALOG.status_uploading,
        UI_COPY_CATALOG.status_downloading,
        UI_COPY_CATALOG.status_paused,
        UI_COPY_CATALOG.status_retrying,
        UI_COPY_CATALOG.status_verifying,
        UI_COPY_CATALOG.status_verified,
        UI_COPY_CATALOG.status_failed,
        UI_COPY_CATALOG.status_cancelled,
    ]
}

pub fn format_bandwidth_label(bandwidth_kbps: u64) -> String {
    if bandwidth_kbps >= 1000 {
        let mbps_whole = bandwidth_kbps / 1000;
        let mbps_tenths = (bandwidth_kbps % 1000) / 100;
        format!("带宽 {}.{} 兆位/秒", mbps_whole, mbps_tenths)
    } else {
        format!("带宽 {} 千位/秒", bandwidth_kbps)
    }
}

pub fn format_summary_label(
    active_count: usize,
    failed_count: usize,
    total_count: usize,
) -> String {
    format!(
        "共 {} 项 · 进行中 {} · 失败 {}",
        total_count, active_count, failed_count
    )
}

pub fn format_direction_priority(direction: &str, priority: &str) -> String {
    format!("{} · {}", direction, priority)
}

pub fn format_chunk_progress(verified: u32, total: u32, percent: u8) -> String {
    let clamped = percent.min(100);
    format!("{}% · {}/{} 片", clamped, verified, total)
}

pub fn format_retry_count(attempts: u8) -> String {
    if attempts == 0 {
        "首次传输".to_string()
    } else {
        format!("已重试 {} 次", attempts)
    }
}
