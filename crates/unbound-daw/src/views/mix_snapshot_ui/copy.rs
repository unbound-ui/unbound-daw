use crate::views::studio_theme::ssot::DawThemeId;

pub const COPY_VIEW_TITLE: &str = "混音快照切换面板";
pub const COPY_VIEW_SUBTITLE: &str = "快照网格 · 过渡滑块 · 差异高亮指示";
pub const COPY_GRID_TITLE: &str = "快照网格";
pub const COPY_MORPH_TITLE: &str = "过渡滑块";
pub const COPY_DIFF_TITLE: &str = "参数差异指示";
pub const COPY_SOURCE_LABEL: &str = "源快照";
pub const COPY_TARGET_LABEL: &str = "目标快照";
pub const COPY_EMPTY_SLOT: &str = "空槽位";
pub const COPY_ACTIVE_BADGE: &str = "当前";
pub const COPY_TARGET_BADGE: &str = "目标";
pub const COPY_MODIFIED_BADGE: &str = "已变更";
pub const COPY_ACC_ROOT: &str = "混音快照切换面板根节点";
pub const COPY_ACC_CANVAS: &str = "混音快照切换画布";

pub const SNAPSHOT_SLOT_NAMES_ZH: [&str; 8] = [
    "前奏",
    "主歌",
    "副歌",
    "桥段",
    "独奏",
    "尾奏",
    "干声对比",
    "参考混音",
];

pub const DIFF_PARAM_NAMES_ZH: [&str; 6] = [
    "音量",
    "声像",
    "静音",
    "独奏",
    "发送",
    "均衡",
];

pub const UI_COPY_CATALOG: &[&str] = &[
    COPY_VIEW_TITLE,
    COPY_VIEW_SUBTITLE,
    COPY_GRID_TITLE,
    COPY_MORPH_TITLE,
    COPY_DIFF_TITLE,
    COPY_SOURCE_LABEL,
    COPY_TARGET_LABEL,
    COPY_EMPTY_SLOT,
    COPY_ACTIVE_BADGE,
    COPY_TARGET_BADGE,
    COPY_MODIFIED_BADGE,
    COPY_ACC_ROOT,
    COPY_ACC_CANVAS,
    "前奏",
    "主歌",
    "副歌",
    "桥段",
    "独奏",
    "尾奏",
    "干声对比",
    "参考混音",
    "音量",
    "声像",
    "静音",
    "发送",
    "均衡",
    "深色工作室",
    "明亮日间",
    "暖色模拟",
    "高对比度",
];

#[must_use]
pub const fn theme_name_zh(theme: DawThemeId) -> &'static str {
    match theme {
        DawThemeId::Dark => "深色工作室",
        DawThemeId::Light => "明亮日间",
        DawThemeId::WarmAnalog => "暖色模拟",
        DawThemeId::HighContrast => "高对比度",
    }
}

#[must_use]
pub fn format_slot_label_zh(index: usize) -> &'static str {
    SNAPSHOT_SLOT_NAMES_ZH[index % SNAPSHOT_SLOT_NAMES_ZH.len()]
}

#[must_use]
pub fn format_diff_param_zh(index: usize) -> &'static str {
    DIFF_PARAM_NAMES_ZH[index % DIFF_PARAM_NAMES_ZH.len()]
}

#[must_use]
pub fn format_morph_percent_zh(norm: f32) -> String {
    let safe = if norm.is_finite() {
        norm.clamp(0.0, 1.0)
    } else {
        0.0
    };
    format!("{:.0}%", safe * 100.0)
}

#[must_use]
pub fn format_diff_count_zh(count: usize) -> String {
    format!("{count} 项差异")
}
