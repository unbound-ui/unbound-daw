pub const COPY_PANEL_TITLE: &str = "时间轴审阅批注与版本盲听对比";
pub const COPY_PANEL_SUBTITLE: &str = "响度自动对齐盲听切换、差分残差监听与时间轴审阅清单";
pub const COPY_FOOTER_HINT: &str = "点击批注时间码即可跳转播放头，支持盲听对比与审阅清单导出";

pub const COPY_ACC_ROOT: &str = "时间轴审阅批注与多版本盲听对比工作台";
pub const COPY_ACC_AUDITION_BAR: &str = "多版本混音响度匹配盲听对比与残差监听栏";
pub const COPY_ACC_ANNOTATION_LIST: &str = "时间轴锚定审阅批注列表";
pub const COPY_ACC_PROGRESS_BAR: &str = "审阅任务进度汇总与导出栏";

pub const COPY_AUDITION_TITLE: &str = "版本盲听对比";
pub const COPY_SLOT_A: &str = "版本 A";
pub const COPY_SLOT_B: &str = "版本 B";
pub const COPY_SLOT_C: &str = "版本 C";
pub const COPY_DELTA_AB: &str = "残差 A-B";
pub const COPY_DELTA_AC: &str = "残差 A-C";
pub const COPY_BLIND_MASK_PREFIX: &str = "盲听槽";
pub const COPY_TOGGLE_BLIND: &str = "盲听模式";
pub const COPY_TOGGLE_LOUDNESS: &str = "响度自动对齐";
pub const COPY_TOGGLE_PHASE: &str = "相位校准";

pub const COPY_ANNOTATION_SECTION_TITLE: &str = "时间轴审阅批注";
pub const COPY_FILTER_ALL: &str = "全部状态";
pub const COPY_STATUS_OPEN: &str = "待处理";
pub const COPY_STATUS_IN_PROGRESS: &str = "处理中";
pub const COPY_STATUS_RESOLVED: &str = "已解决";
pub const COPY_BTN_ADD_AT_PLAYHEAD: &str = "在播放头添加批注";

pub const COPY_SUMMARY_TITLE: &str = "审阅进度汇总";
pub const COPY_BTN_EXPORT_MD: &str = "导出审阅清单";
pub const COPY_BTN_EXPORT_JSON: &str = "导出数据清单";

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_PANEL_TITLE,
    COPY_PANEL_SUBTITLE,
    COPY_FOOTER_HINT,
    COPY_ACC_ROOT,
    COPY_ACC_AUDITION_BAR,
    COPY_ACC_ANNOTATION_LIST,
    COPY_ACC_PROGRESS_BAR,
    COPY_AUDITION_TITLE,
    COPY_SLOT_A,
    COPY_SLOT_B,
    COPY_SLOT_C,
    COPY_DELTA_AB,
    COPY_DELTA_AC,
    COPY_BLIND_MASK_PREFIX,
    COPY_TOGGLE_BLIND,
    COPY_TOGGLE_LOUDNESS,
    COPY_TOGGLE_PHASE,
    COPY_ANNOTATION_SECTION_TITLE,
    COPY_FILTER_ALL,
    COPY_STATUS_OPEN,
    COPY_STATUS_IN_PROGRESS,
    COPY_STATUS_RESOLVED,
    COPY_BTN_ADD_AT_PLAYHEAD,
    COPY_SUMMARY_TITLE,
    COPY_BTN_EXPORT_MD,
    COPY_BTN_EXPORT_JSON,
];

#[must_use]
pub fn format_lufs_trim(lufs: f32, trim_db: f32) -> String {
    if !lufs.is_finite() || lufs <= -90.0 {
        return "-- LUFS".to_string();
    }
    format!("{lufs:.1} LUFS ({trim_db:+.1} dB)")
}

#[must_use]
pub fn format_delta_corr(delta_db: f32, corr: f32) -> String {
    if !delta_db.is_finite() || !corr.is_finite() {
        return "残差 -- dBFS · 相关 --".to_string();
    }
    format!("残差 {delta_db:.1} dBFS · 相关 {corr:+.2}")
}

#[must_use]
pub fn format_progress_counts(open: usize, in_progress: usize, resolved: usize) -> String {
    let total = open + in_progress + resolved;
    let pct = if total > 0 {
        (resolved as f64 * 100.0) / (total as f64)
    } else {
        0.0
    };
    format!("待处理 {open} · 处理中 {in_progress} · 已解决 {resolved}（完成 {pct:.0}%）")
}
